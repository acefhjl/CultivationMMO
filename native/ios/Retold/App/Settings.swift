import SwiftUI

/// Every setting the player can change. Defaults match the original game where there is one.
final class Settings: ObservableObject {
    static let shared = Settings()

    // Text
    @AppStorage("textSpeed") var textSpeed = 3            // 0 instant, 1 fast, 3 medium, 5 slow
    @AppStorage("holdToSpeedText") var holdToSpeedText = true
    // Moving
    @AppStorage("walkSpeed") var walkSpeed = 1            // pixels per frame; 1 is the original
    @AppStorage("runWithB") var runWithB = true
    @AppStorage("runSpeed") var runSpeed = 2
    // Look
    @AppStorage("colors") var colors = 0                  // 0 Super Game Boy, 1 classic green, 2 grey
    @AppStorage("fillScreen") var fillScreen = true
    @AppStorage("smoothPixels") var smoothPixels = false
    @AppStorage("fades") var fades = true
    @AppStorage("terrain") var terrain = false
    @AppStorage("tilt") var tilt = 35.0
    @AppStorage("zoom") var zoom = 100.0
    @AppStorage("follower") var follower = true
    @AppStorage("skin") var skin = 0
    @AppStorage("encounters") var encounters = 100
    @AppStorage("battleSpeed") var battleSpeed = 1
    @AppStorage("gentleLoss") var gentleLoss = false
    @AppStorage("effectsLevel") var effectsLevel = 0.55
    @AppStorage("musicLevel") var musicLevel = 0.3
    @AppStorage("softAudio") var softAudio = true
    @AppStorage("customPack") var pack = Data()
    @AppStorage("packOn") var packOn = false
    // Controls
    @AppStorage("controlsSize") var controlsSize = 1.0
    @AppStorage("controlsOpacity") var controlsOpacity = 0.85
    @AppStorage("haptics") var haptics = true
    @AppStorage("showControlsWithController") var showControlsWithController = false

    /// Sends the engine's settings to a running game.
    func apply(to s: Session) {
        s.set(RETOLD_OPT_TEXT_SPEED, textSpeed)
        s.set(RETOLD_OPT_HOLD_TO_SPEED_TEXT, holdToSpeedText ? 1 : 0)
        s.set(RETOLD_OPT_WALK_SPEED, walkSpeed)
        s.set(RETOLD_OPT_RUN_WITH_B, runWithB ? 1 : 0)
        s.set(RETOLD_OPT_RUN_SPEED, runSpeed)
        s.set(RETOLD_OPT_COLORS, colors == 3 ? 0 : colors)
        s.set(RETOLD_OPT_FADES, fades ? 1 : 0)
        s.set(8, terrain ? 1 : 0)
        s.set(9, Int(tilt))
        s.set(10, Int(zoom))
        s.set(11, colors == 3 ? 1 : 0)
        s.set(12, follower ? 1 : 0)
        s.set(13, skin)
        s.set(14, encounters)
        s.set(15, battleSpeed)
        s.set(16, gentleLoss ? 1 : 0)
        s.applyMod(packOn ? pack : Data())
    }
}

struct SettingsView: View {
    @ObservedObject var settings = Settings.shared
    // A property wrapper nested in an ObservableObject does not invalidate
    // conditional rows on every OS. Bind their dependencies in the form.
    @AppStorage("terrain") private var terrain = false
    @AppStorage("runWithB") private var runWithB = true
    @AppStorage("tilt") private var tilt = 35.0
    @AppStorage("zoom") private var zoom = 100.0
    @AppStorage("musicLevel") private var musicLevel = 0.3
    @AppStorage("effectsLevel") private var effectsLevel = 0.55
    @Environment(\.dismiss) private var dismiss

    private var camera: some View {
        Section("Camera") {
            Toggle("Voxel terrain", isOn: $terrain)
            if terrain {
                LabeledContent("Camera tilt", value: "\(Int(tilt))°")
                Slider(value: $tilt, in: 0...60, step: 1).accessibilityLabel("Camera tilt").accessibilityIdentifier("camera-tilt")
            }
            LabeledContent("Zoom", value: "\(Int(zoom))%")
            Slider(value: $zoom, in: 75...200, step: 5).accessibilityLabel("Zoom")
            Picker("Player skin", selection: $settings.skin) {
                Text("Original").tag(0)
                ForEach(2...16, id: \.self) { n in Text("Sprite \(n)").tag(n) }
            }
            Toggle("Companion in Yellow", isOn: $settings.follower)
        }
    }
    private var encounters: some View {
        Section("Battle rules") {
            Picker("Wild encounters", selection: $settings.encounters) {
                Text("Off").tag(0); Text("Half").tag(50); Text("Standard").tag(100); Text("Double").tag(200)
            }
            Picker("Battle speed", selection: $settings.battleSpeed) {
                Text("1×").tag(1); Text("2×").tag(2); Text("4×").tag(4)
            }
            Toggle("Keep funds after defeat", isOn: $settings.gentleLoss)
        }
    }
    private var sound: some View {
        Section("Sound") {
            LabeledContent("Retold music", value: musicLevel.formatted(.percent.precision(.fractionLength(0))))
            Slider(value: $musicLevel).accessibilityLabel("Retold music")
            Toggle("Soft music filter", isOn: $settings.softAudio)
            LabeledContent("Effects", value: effectsLevel.formatted(.percent.precision(.fractionLength(0))))
            Slider(value: $effectsLevel).accessibilityLabel("Effects")
        }
    }
    var body: some View {
        NavigationStack {
            Form {
                Section("Text") {
                    Picker("Text speed", selection: $settings.textSpeed) {
                        Text("Instant").tag(0)
                        Text("Fast").tag(1)
                        Text("Medium").tag(3)
                        Text("Slow").tag(5)
                    }
                    Toggle("Hold A or B to speed it up", isOn: $settings.holdToSpeedText)
                }
                Section("Moving") {
                    Picker("Walking speed", selection: $settings.walkSpeed) {
                        Text("Original").tag(1)
                        Text("2×").tag(2)
                        Text("3×").tag(3)
                        Text("4×").tag(4)
                    }
                    Toggle("Hold B to run", isOn: $runWithB)
                    if runWithB {
                        Picker("Running speed", selection: $settings.runSpeed) {
                            Text("2×").tag(2)
                            Text("3×").tag(3)
                            Text("4×").tag(4)
                        }
                    }
                }
                Section("Look") {
                    Picker("Colours", selection: $settings.colors) {
                        Text("Super Game Boy").tag(0)
                        Text("Game Boy Color · Yellow").tag(3)
                        Text("Classic green").tag(1)
                        Text("Grey").tag(2)
                    }
                    Picker("Screen", selection: $settings.fillScreen) {
                        Text("Fill the screen").tag(true)
                        Text("Original size").tag(false)
                    }
                    Picker("Pixels", selection: $settings.smoothPixels) {
                        Text("Sharp").tag(false)
                        Text("Smooth").tag(true)
                    }
                    Toggle("Fade through doors", isOn: $settings.fades)
                }
                camera
                encounters
                ModSettings()
                sound
                Section("Controls") {
                    VStack(alignment: .leading) {
                        Text("Button size")
                        Slider(value: $settings.controlsSize, in: 0.7...1.4)
                    }
                    VStack(alignment: .leading) {
                        Text("See-through")
                        Slider(value: $settings.controlsOpacity, in: 0.2...1.0)
                    }
                    Toggle("Vibrate on press", isOn: $settings.haptics)
                    Toggle("Keep touch buttons with a controller", isOn: $settings.showControlsWithController)
                }
                Section {
                    LabeledContent("Version", value: Bundle.main.versionLine)
                    Text("Thanks to the pret community, whose work documents how the original games run.")
                        .font(.footnote)
                        .foregroundStyle(.secondary)
                }
            }
            .navigationTitle("Settings")
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .confirmationAction) {
                    Button("Done") { dismiss() }
                }
            }
        }
    }
}

extension Bundle {
    var versionLine: String {
        let v = infoDictionary?["CFBundleShortVersionString"] as? String ?? "?"
        let b = infoDictionary?["CFBundleVersion"] as? String ?? "?"
        return "\(v) (build \(b))"
    }
}
