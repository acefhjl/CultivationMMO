import SwiftUI

@main
struct RetoldApp: App {
    #if DEBUG && targetEnvironment(simulator)
    init() {
        // Provide an actual file in the simulator's Files app. The test must
        // select it through UIDocumentPicker just like a player would.
        if UserDefaults.standard.string(forKey: "retoldTestSuite") == "transfer" {
            var data = Data(count: 32768)
            let ok = data.withUnsafeMutableBytes { bytes in
                retold_sample_save(bytes.bindMemory(to: UInt8.self).baseAddress, bytes.count) == 1
            }
            if ok { try? data.write(to: URL.documentsDirectory.appendingPathComponent("June.sav"), options: .atomic) }
        }
    }
    #endif
    var body: some Scene {
        WindowGroup {
            Group {
                #if DEBUG && targetEnvironment(simulator)
                if ProcessInfo.processInfo.arguments.contains("-retoldField") {
                    PlayView(game: UserDefaults.standard.string(forKey: "retoldTestSuite") == "trail" ? .yellow : .red)
                } else {
                    LibraryView()
                }
                #else
                LibraryView()
                #endif
            }.preferredColorScheme(.dark)
        }
    }
}
