import Combine
import Foundation

/// The player's own cartridge files, kept privately inside the app, one per game, plus the
/// spot each game was left at.
final class Cartridges: ObservableObject {
    static let shared = Cartridges()

    @Published private(set) var installed: Set<Game> = []

    private let root: URL = {
        let base = FileManager.default.urls(for: .applicationSupportDirectory, in: .userDomainMask)[0]
        #if DEBUG && targetEnvironment(simulator)
        if ProcessInfo.processInfo.arguments.contains("-retoldField") {
            // UI test cases use separate, persistent sandboxes, including on relaunch.
            let suite = UserDefaults.standard.string(forKey: "retoldTestSuite") ?? "field"
            if ["field", "transfer", "battle", "names", "trainer", "trail"].contains(suite) {
                return base.appendingPathComponent("Retold-" + suite, isDirectory: true)
            }
        }
        #endif
        return base.appendingPathComponent("Retold", isDirectory: true)
    }()

    private var cartFolder: URL { root.appendingPathComponent("Cartridges", isDirectory: true) }
    private var saveFolder: URL { root.appendingPathComponent("Resume", isDirectory: true) }

    init() {
        for dir in [cartFolder, saveFolder] {
            try? FileManager.default.createDirectory(at: dir, withIntermediateDirectories: true)
        }
        refresh()
    }

    private func cartURL(_ g: Game) -> URL { cartFolder.appendingPathComponent("\(g.rawValue).cart") }
    private func resumeURL(_ g: Game) -> URL { saveFolder.appendingPathComponent("\(g.rawValue).resume") }

    func refresh() {
        installed = Set(Game.allCases.filter { FileManager.default.fileExists(atPath: cartURL($0).path) })
    }

    /// Only an unrecognised cartridge returns nil. File errors go back to the library.
    @MainActor
    func add(_ data: Data) async throws -> Game? {
        // Unpacking and checking a cartridge can be slow, especially for ZIPs.
        let decode = Task.detached(priority: .userInitiated) { findCartridge(in: data) }
        guard let (game, cart) = await decode.value else { return nil }
        try cart.write(to: cartURL(game), options: .atomic)
        refresh()
        return game
    }

    func cartridge(_ g: Game) -> Data? { try? Data(contentsOf: cartURL(g)) }

    func remove(_ g: Game) {
        try? FileManager.default.removeItem(at: cartURL(g))
        try? FileManager.default.removeItem(at: resumeURL(g))
        refresh()
    }

    func resume(_ g: Game) -> Data? { try? Data(contentsOf: resumeURL(g)) }

    func saveResume(_ g: Game, _ data: Data) {
        guard !data.isEmpty else { return }
        try? data.write(to: resumeURL(g), options: .atomic)
    }

    enum Slot: String { case manual, quick }
    private func slotURL(_ g: Game, _ slot: Slot) -> URL {
        saveFolder.appendingPathComponent("\(g.rawValue).\(slot.rawValue)")
    }
    func read(_ g: Game, slot: Slot) -> Data? { try? Data(contentsOf: slotURL(g, slot)) }
    func write(_ g: Game, _ data: Data, slot: Slot) -> Bool {
        guard !data.isEmpty else { return false }
        do { try data.write(to: slotURL(g, slot), options: .atomic); return true } catch { return false }
    }

    func replaceResume(_ g: Game, data: Data) throws {
        guard !data.isEmpty else { throw CocoaError(.fileWriteUnknown) }
        try data.write(to: resumeURL(g), options: .atomic)
    }
}
