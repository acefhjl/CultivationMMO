import SwiftUI
import UniformTypeIdentifiers
import UIKit

/// Files always supplies a copy. Keep the original battery image separate
/// from the manual and quick save slots. Export never writes back into the source URL.
struct TransferView: View {
    let game: Game
    let surface: PlaySurface
    @Environment(\.dismiss) private var dismiss
    @State private var request = 0
    @State private var exportURL: URL?
    @State private var prompt = false
    @State private var incoming: Data?
    @State private var message: String?
    @State private var hasSource = false

    var body: some View {
        NavigationStack {
            Form {
                Section {
                    Button { export(battery: false) } label: { Label("Export progress", systemImage: "square.and.arrow.up") }
                    Button { exportURL = nil; request += 1 } label: { Label("Import save", systemImage: "square.and.arrow.down") }
                } header: { Text("Retold") } footer: {
                    Text("Open a Retold backup or a 32 KB cartridge save for \(game.name). Import replaces auto-resume, not the manual slot.")
                }
                if hasSource {
                    Section {
                        Button { export(battery: true) } label: { Label("Export updated copy", systemImage: "doc.on.doc") }
                    } header: { Text("Cartridge copy") } footer: {
                        Text("Includes your party, PC boxes, items, funds, names and Pokédex. The copy keeps the original location and story progress.")
                    }
                }
            }
            .navigationTitle("Save transfer").navigationBarTitleDisplayMode(.inline)
            .toolbar { ToolbarItem(placement: .confirmationAction) { Button("Done") { dismiss() } } }
            .onAppear { hasSource = surface.session?.exportBattery() != nil }
            .background(SavePicker(request: request, exportURL: exportURL) { result in
                switch result {
                case .success(let bytes?):
                    incoming = bytes
                    prompt = true
                case .success(nil): break
                case .failure(let error): message = error.localizedDescription
                }
            })
            .alert("Load this save?", isPresented: $prompt) {
                Button("Cancel", role: .cancel) { incoming = nil }
                Button("Replace auto-resume", role: .destructive) {
                    guard let bytes = incoming else { return }
                    incoming = nil
                    if surface.restore(bytes) { dismiss() }
                    else { message = "This save could not be loaded. Your progress is unchanged." }
                }
            } message: {
                Text("Use a save from \(game.name). Cartridge imports include your profile, location, party, PC boxes, items and Pokédex. Story scripts don’t transfer.")
            }
            .alert("Save transfer", isPresented: Binding(get: { message != nil }, set: { if !$0 { message = nil } })) { Button("OK") { message = nil } } message: { Text(message ?? "") }
        }
    }
    private func export(battery: Bool) {
        guard let session = surface.session else { return }
        let data: Data
        let filename: String
        if battery {
            guard let copy = session.exportBattery() else {
                message = "Couldn’t safely update the cartridge copy. Export a Retold backup instead."
                return
            }
            data = copy; filename = "\(game.name)-copy.sav"
        } else {
            data = session.save(); filename = "\(game.name).retold"
        }
        do {
            guard !data.isEmpty else { throw CocoaError(.fileWriteUnknown) }
            let folder = FileManager.default.temporaryDirectory.appendingPathComponent("RetoldExports", isDirectory: true)
            try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
            let url = folder.appendingPathComponent(filename)
            try data.write(to: url, options: .atomic)
            exportURL = url
            request += 1
        } catch { message = error.localizedDescription }
    }
}

/// Use the same permanent anchor and dismissal ordering as cartridge imports.
/// The delegate, not sheet.onDismiss, owns the result. This also preserves the
/// exact .sav and .retold file extensions when the provider doesn't know them.
struct SavePicker: UIViewControllerRepresentable {
    let request: Int
    var exportURL: URL? = nil
    var limit = 524288
    let finish: (Result<Data?, Error>) -> Void
    func makeCoordinator() -> Coordinator { Coordinator(request) }
    func makeUIViewController(context: Context) -> UIViewController { UIViewController() }
    func updateUIViewController(_ presenter: UIViewController, context: Context) {
        let c = context.coordinator
        guard request != c.request else { return }
        c.request = request
        let picker: UIDocumentPickerViewController
        if let exportURL {
            picker = UIDocumentPickerViewController(forExporting: [exportURL], asCopy: true)
        } else {
            picker = UIDocumentPickerViewController(forOpeningContentTypes: [.data], asCopy: true)
            picker.allowsMultipleSelection = false
        }
        #if DEBUG && targetEnvironment(simulator)
        if ProcessInfo.processInfo.arguments.contains("-retoldField") {
            picker.directoryURL = URL.documentsDirectory
        }
        #endif
        picker.shouldShowFileExtensions = true
        picker.delegate = c
        c.active = picker
        c.selection = self
        presenter.present(picker, animated: true)
    }
    @MainActor final class Coordinator: NSObject, UIDocumentPickerDelegate {
        var request: Int
        var selection: SavePicker?
        weak var active: UIDocumentPickerViewController?
        init(_ value: Int) { request = value }
        func documentPickerWasCancelled(_ controller: UIDocumentPickerViewController) {
            if active === controller { active = nil; selection = nil }
        }
        func documentPicker(_ controller: UIDocumentPickerViewController, didPickDocumentsAt urls: [URL]) {
            guard controller === active, let selection else { return }
            active = nil
            self.selection = nil
            guard selection.exportURL == nil else { return }
            let result = Result<Data?, Error> {
                guard let url = urls.first else { throw CocoaError(.fileReadUnknown) }
                let file = try FileHandle(forReadingFrom: url)
                defer { try? file.close() }
                guard let data = try file.read(upToCount: selection.limit + 1), !data.isEmpty, data.count <= selection.limit else {
                    throw CocoaError(.fileReadCorruptFile)
                }
                return data
            }
            var delivered = false
            let done = {
                guard !delivered, self.request == selection.request else { return }
                delivered = true
                selection.finish(result)
            }
            if controller.isBeingDismissed, let transition = controller.transitionCoordinator,
               transition.animate(alongsideTransition: nil, completion: { _ in done() }) { return }
            if controller.presentingViewController != nil && !controller.isBeingDismissed {
                controller.dismiss(animated: true, completion: done)
            } else { done() }
        }
    }
}
