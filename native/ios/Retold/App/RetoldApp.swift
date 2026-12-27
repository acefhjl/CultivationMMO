import SwiftUI

@main
struct RetoldApp: App {
    var body: some Scene {
        WindowGroup {
            Group {
                #if DEBUG && targetEnvironment(simulator)
                if ProcessInfo.processInfo.arguments.contains("-retoldField") {
                    PlayView(game: .red)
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
