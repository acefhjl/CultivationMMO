import AVFoundation

/// Procedural sounds, not samples or sequences from any existing game. Each
/// area has its own little twelve-pulse texture. Build its loop only on change.
@MainActor
final class PlayAudio {
    private let engine = AVAudioEngine()
    private let effects = AVAudioPlayerNode()
    private let music = AVAudioPlayerNode()
    private let filter = AVAudioUnitEQ(numberOfBands: 1)
    private let format = AVAudioFormat(standardFormatWithSampleRate: 24_000, channels: 1)!
    private var cue: UInt32?
    private var enabled = false
    private var clips: [UInt8: AVAudioPCMBuffer] = [:]

    init() {
        for node in [effects as AVAudioNode, music, filter] { engine.attach(node) }
        engine.connect(effects, to: engine.mainMixerNode, format: format)
        engine.connect(music, to: filter, format: format)
        engine.connect(filter, to: engine.mainMixerNode, format: format)
        let band = filter.bands[0]
        band.filterType = .lowPass
        band.bypass = false
        for i in UInt8(1)...4 { clips[i] = effect(i) }
    }
    func configure(_ settings: Settings) {
        effects.volume = Float(settings.effectsLevel)
        music.volume = Float(settings.musicLevel)
        filter.bands[0].frequency = Float(settings.softAudio ? 1300 : 10000)
        enabled = effects.volume > 0 || music.volume > 0
        if !enabled { stop() }
    }
    func stop() {
        if engine.isRunning { effects.stop(); music.stop(); engine.pause() }
        cue = nil
    }
    func update(area: UInt32, effect: UInt8) {
        guard enabled else { return }
        if !engine.isRunning {
            guard (try? engine.start()) != nil else { enabled = false; return }
        }
        if effect != 0, effects.volume > 0, let buffer = clips[effect] {
            effects.scheduleBuffer(buffer, at: nil, options: .interrupts)
            if !effects.isPlaying { effects.play() }
        }
        if music.volume > 0, area != cue {
            cue = area
            music.stop()
            music.scheduleBuffer(loop(area), at: nil, options: .loops)
            music.play()
        }
    }
    private func buffer(_ count: Int) -> AVAudioPCMBuffer {
        let b = AVAudioPCMBuffer(pcmFormat: format, frameCapacity: AVAudioFrameCount(count))!
        b.frameLength = b.frameCapacity
        return b
    }
    private func effect(_ id: UInt8) -> AVAudioPCMBuffer {
        let count = [0, 1350, 4600, 3300, 5100][Int(id)]
        let b = buffer(count), x = b.floatChannelData![0]
        var phase = 0.0
        for i in 0..<count {
            let t = Double(i)/Double(count)
            let hz: Double
            switch id {
            case 1: hz = 790 - 410*t
            case 2: hz = 200 + 95*sin(11*t)
            case 3: hz = 480*exp(-3*t)
            default: hz = 430 + 660*t
            }
            phase += hz * .pi / 12000
            let tone = sin(phase) + (id == 3 ? 0.44*sin(phase*3.83) : 0.19*sin(2*phase))
            x[i] = Float(0.30 * tone * min(1,t*40) * (1-t) * (1-t))
        }
        return b
    }
    private func loop(_ area: UInt32) -> AVAudioPCMBuffer {
        let stride = 8600 + Int(area % 7)*580
        let b = buffer(stride*12), x = b.floatChannelData![0]
        let scale = [0, 3, 7, 10, 14, 19]
        var seed = UInt64(area) + 2371
        for pulse in 0..<12 {
            seed = seed &* 1664525 &+ 1013904223
            let note = scale[Int((seed >> 16) % 6)]
            let root = 98.0 * pow(2, Double(area%9) / 12)
            let hz = root * pow(2, Double(note)/12)
            for i in 0..<stride {
                let t = Double(i)/Double(stride)
                let phase = 2 * Double.pi * Double(i) / 24000
                let bell = sin(hz*phase) + 0.21*sin(hz*phase*2.01)
                let bed = 0.48*sin(phase*root*(pulse % 4 == 0 ? 0.5 : 1.0))
                let env = min(1,t*25) * exp(-3.8*t) * (1-t)
                x[pulse*stride+i] = Float(0.16 * env * (bell + bed))
            }
        }
        return b
    }
}
