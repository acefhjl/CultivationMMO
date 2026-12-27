import SwiftUI

/// Playing a game: the picture, the controls, and a small menu button.
struct PlayView: View {
    let game: Game
    @Environment(\.dismiss) private var dismiss
    @State private var surface = PlaySurface()
    @State private var panel: PlayPanel?
    @State private var failed: String?
    @State private var showMenu = false
    @State private var showSettings = false
    @State private var leaving = false
    @State private var transfers = false

    var body: some View {
        ZStack(alignment: .topTrailing) {
            SurfaceHost(surface: surface)
                .ignoresSafeArea()
            if let failed {
                VStack(spacing: 16) {
                    Text(failed)
                        .multilineTextAlignment(.center)
                        .foregroundStyle(.white)
                    Button("Back to games") { dismiss() }
                        .buttonStyle(.borderedProminent)
                }
                .padding(32)
                .frame(maxWidth: .infinity, maxHeight: .infinity)
            } else if let panel {
                PanelView(panel: panel, game: game, select: surface.select, edit: surface.edit, openSaves: surface.openStart, leave: { dismiss() })
                    .id(panel.mode)
            } else {
                Button {
                    surface.running = false
                    surface.saveNow()
                    showMenu = true
                } label: {
                    Image(systemName: "pause.fill")
                        .font(.system(size: 15, weight: .bold))
                        .foregroundStyle(.white.opacity(0.9))
                        .frame(width: 40, height: 40)
                        .background(.ultraThinMaterial, in: Circle())
                }
                .accessibilityLabel("Pause")
                .padding(.trailing, 14)
                .padding(.top, 4)
            }
        }
        .statusBarHidden()
        .persistentSystemOverlays(.hidden)
        .onAppear(perform: start)
        .onDisappear {
            surface.running = false
            surface.saveNow()
            surface.onPanel = nil
        }
        .confirmationDialog("Paused", isPresented: $showMenu, titleVisibility: .visible) {
            Button("Keep playing") { surface.running = true }
            Button("Start menu") { surface.openStart(); surface.running = true }
            Button("Settings") { showSettings = true }
            Button("Save transfer") { transfers = true }
            Button("Back to games") {
                leaving = true
                surface.saveNow()
                dismiss()
            }
        }
        .onChange(of: showMenu) { _, open in
            // Closing the menu by tapping outside it carries on playing.
            if !open && !showSettings && !transfers && !leaving && failed == nil { surface.running = true }
        }
        .sheet(isPresented: $transfers, onDismiss: { surface.running = true }) {
            TransferView(game: game, surface: surface)
        }
        .sheet(isPresented: $showSettings, onDismiss: {
            surface.applySettings()
            surface.running = true
        }) {
            SettingsView()
        }
    }

    private func start() {
        guard surface.session == nil else { return }
        let candidate: Session?
        let demo: Bool
        #if DEBUG && targetEnvironment(simulator)
        demo = ProcessInfo.processInfo.arguments.contains("-retoldField")
        candidate = demo ? Session(fixture: game) : Cartridges.shared.cartridge(game).flatMap { Session(game: game, cartridge: $0) }
        #else
        demo = false
        candidate = Cartridges.shared.cartridge(game).flatMap { Session(game: game, cartridge: $0) }
        #endif
        guard let session = candidate else {
            failed = "Couldn't start \(game.name). Your save has not been changed."
            return
        }
        var loaded = demo
        if let resume = Cartridges.shared.resume(game) {
            guard session.load(resume) else {
                failed = "Couldn't read the auto-resume. Your saves are unchanged."
                return
            }
            loaded = true
        }
        session.title(loaded: loaded)
        surface.onPanel = { [binding = $panel] next in binding.wrappedValue = next }
        surface.game = game
        surface.session = session
        surface.applySettings()
        surface.running = true
        surface.updatePanel()
    }
}

private struct SurfaceHost: UIViewRepresentable {
    let surface: PlaySurface
    func makeUIView(context: Context) -> PlaySurface { surface }
    func updateUIView(_ view: PlaySurface, context: Context) {}
}
