import CoreGraphics
import Foundation

/// The games Retold knows, in the engine's numbering.
enum Game: Int32, CaseIterable, Identifiable {
    case red = 1, blue, yellow, gold, silver, crystal, fireRed, leafGreen, ruby, sapphire, emerald

    var id: Int32 { rawValue }

    var name: String {
        switch self {
        case .red: "Red"
        case .blue: "Blue"
        case .yellow: "Yellow"
        case .gold: "Gold"
        case .silver: "Silver"
        case .crystal: "Crystal"
        case .fireRed: "FireRed"
        case .leafGreen: "LeafGreen"
        case .ruby: "Ruby"
        case .sapphire: "Sapphire"
        case .emerald: "Emerald"
        }
    }

    var era: String {
        switch self {
        case .red, .blue, .yellow: "Kanto · Game Boy"
        case .gold, .silver, .crystal: "Johto · Game Boy Color"
        case .fireRed, .leafGreen: "Kanto · Game Boy Advance"
        case .ruby, .sapphire, .emerald: "Hoenn · Game Boy Advance"
        }
    }

    var playable: Bool { retold_game_playable(rawValue) == 1 }
}

/// Looks inside a file (or a zip) for a supported cartridge.
func findCartridge(in data: Data) -> (Game, Data)? {
    var out: UnsafeMutablePointer<UInt8>?
    var outLen = 0
    let number = data.withUnsafeBytes { raw in
        retold_find_cartridge(raw.bindMemory(to: UInt8.self).baseAddress, raw.count, &out, &outLen)
    }
    guard number != 0, let game = Game(rawValue: number), let out else { return nil }
    let cart = Data(bytes: out, count: outLen)
    retold_free_buffer(out, outLen)
    return (game, cart)
}

/// One running game.
final class Session {
    private let handle: OpaquePointer
    let game: Game

    init?(game: Game, cartridge: Data) {
        guard let h = cartridge.withUnsafeBytes({ raw in
            retold_open(raw.bindMemory(to: UInt8.self).baseAddress, raw.count)
        }) else { return nil }
        handle = h
        self.game = game
    }

    #if DEBUG && targetEnvironment(simulator)
    init?(fixture game: Game) {
        guard let h = retold_fixture(UInt8(game.rawValue)) else { return nil }
        handle = h
        self.game = game
    }
    #endif

    deinit { retold_close(handle) }

    func setView(tilesWide: Int, tilesHigh: Int) {
        retold_set_view(handle, UInt32(tilesWide), UInt32(tilesHigh))
    }

    func set(_ key: Int32, _ value: Int) {
        retold_set_option(handle, UInt32(key), Int32(value))
    }

    @discardableResult
    func step(buttons: UInt32) -> Bool { retold_step(handle, buttons) == 1 }

    /// The current picture.
    func image() -> CGImage? {
        var w: UInt32 = 0
        var h: UInt32 = 0
        guard let px = retold_pixels(handle, &w, &h), w > 0, h > 0 else { return nil }
        let data = Data(bytes: px, count: Int(w * h) * 4)
        guard let provider = CGDataProvider(data: data as CFData) else { return nil }
        return CGImage(
            width: Int(w), height: Int(h), bitsPerComponent: 8, bitsPerPixel: 32, bytesPerRow: Int(w) * 4,
            space: CGColorSpaceCreateDeviceRGB(),
            bitmapInfo: CGBitmapInfo(rawValue: CGImageAlphaInfo.noneSkipLast.rawValue),
            provider: provider, decode: nil, shouldInterpolate: false, intent: .defaultIntent)
    }

    func save() -> Data {
        let size = retold_save(handle, nil, 0)
        var out = Data(count: size)
        _ = out.withUnsafeMutableBytes { raw in
            retold_save(handle, raw.bindMemory(to: UInt8.self).baseAddress, size)
        }
        return out
    }

    @discardableResult
    func load(_ data: Data) -> Bool {
        data.withUnsafeBytes { raw in
            retold_load(handle, raw.bindMemory(to: UInt8.self).baseAddress, raw.count) == 1
        }
    }
}

/// Button bits, as the engine wants them.
struct Pad: OptionSet {
    let rawValue: UInt32
    static let a = Pad(rawValue: 1)
    static let b = Pad(rawValue: 2)
    static let select = Pad(rawValue: 4)
    static let start = Pad(rawValue: 8)
    static let right = Pad(rawValue: 16)
    static let left = Pad(rawValue: 32)
    static let up = Pad(rawValue: 64)
    static let down = Pad(rawValue: 128)
}

struct PlayPanel: Decodable {
    struct Row: Decodable {
        let title, detail, icon: String
        let health: Double?
    }
    let mode, title, subtitle, body, player, rival: String
    let cash, cursor: Int
    let resume: Bool
    let rows: [Row]
    let log: [String]
    let foe, lead: Row?
}

extension Session {
    var active: Bool { retold_active(handle) == 1 }
    var revision: UInt32 { retold_panel_revision(handle) }
    var area: UInt32 { retold_area(handle) }
    func title(loaded: Bool) { retold_title(handle, loaded ? 1 : 0) }
    func select(_ index: Int) { retold_select(handle, Int32(index)) }
    func sound() -> UInt8 { retold_sound(handle) }
    func request() -> UInt8 { retold_io(handle) }
    func report(_ request: UInt8, ok: Bool) { retold_io_result(handle, request, ok ? 1 : 0) }
    func panel() -> PlayPanel? {
        let size = retold_panel(handle, nil, 0)
        guard size > 0 && size < 1_048_576 else { return nil }
        var data = Data(count: size)
        let count = data.withUnsafeMutableBytes { retold_panel(handle, $0.bindMemory(to: UInt8.self).baseAddress, size) }
        guard count == size else { return nil }
        return try? JSONDecoder().decode(PlayPanel.self, from: data)
    }
    func edit(_ player: String, rival: String, cash: UInt32) -> Bool {
        let a = Array(player.utf8), b = Array(rival.utf8)
        return retold_profile(handle, a, a.count, b, b.count, cash) == 1
    }
}

extension Session {
    func readBattery(_ bytes: Data) -> Bool {
        bytes.withUnsafeBytes { retold_import_battery(handle, $0.bindMemory(to: UInt8.self).baseAddress, bytes.count) == 1 }
    }
    func patchBattery(_ bytes: Data) -> Data? {
        var copy = Data(count: 32768)
        let ok = bytes.withUnsafeBytes { src in
            copy.withUnsafeMutableBytes { dst in
                retold_patch_battery(handle, src.bindMemory(to: UInt8.self).baseAddress, src.count, dst.bindMemory(to: UInt8.self).baseAddress, dst.count) == 1
            }
        }
        return ok ? copy : nil
    }
}

extension Session {
    static func validMod(_ data: Data) -> Bool {
        data.withUnsafeBytes { retold_mod(nil, $0.bindMemory(to: UInt8.self).baseAddress, data.count) == 1 }
    }
    func applyMod(_ data: Data) {
        data.withUnsafeBytes { raw in
            _ = retold_mod(handle, raw.bindMemory(to: UInt8.self).baseAddress, raw.count)
        }
    }
}
