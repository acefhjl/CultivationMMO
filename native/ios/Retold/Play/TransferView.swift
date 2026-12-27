import SwiftUI
import UniformTypeIdentifiers

/// Files always supplies a copy. Keep the original battery image separate
/// from both Retold slots. Export never writes back into the source URL.
struct TransferView: View {
    let game: Game
    let surface: PlaySurface
    @Environment(\.dismiss) private var dismiss
    @State private var importing = false
    @State private var exporting = false
    @State private var prompt = false
    @State private var output = SaveFile(bytes: Data())
    @State private var filename = ""
    @State private var incoming: Data?
    @State private var message: String?
    @State private var hasSource = false

    var body: some View {
        NavigationStack {
            Form {
                Section {
                    Button { export(battery: false) } label: { Label("Export progress", systemImage: "square.and.arrow.up") }
                    Button { importing = true } label: { Label("Import save", systemImage: "square.and.arrow.down") }
                } header: { Text("Retold") } footer: {
                    Text("Open a Retold backup or a 32 KB cartridge save for \(game.name). Import replaces auto-resume, not the manual slot.")
                }
                if hasSource {
                    Section {
                        Button { export(battery: true) } label: { Label("Export updated copy", systemImage: "doc.on.doc") }
                    } header: { Text("Cartridge copy") } footer: {
                        Text("Updates the names, funds, items and matching party in a copy of your imported save. The cartridge’s original location, boxes and story are preserved.")
                    }
                }
            }
            .navigationTitle("Save transfer").navigationBarTitleDisplayMode(.inline)
            .toolbar { ToolbarItem(placement: .confirmationAction) { Button("Done") { dismiss() } } }
            .onAppear { hasSource = Cartridges.shared.source(game) != nil }
            .sheet(isPresented: $importing, onDismiss: { if incoming != nil { prompt = true } }) {
                SavePicker { result in
                    importing = false
                    switch result {
                    case .success(let bytes): incoming = bytes
                    case .failure(let error): message = error.localizedDescription
                    }
                }
            }
            .fileExporter(isPresented: $exporting, document: output, contentType: .data, defaultFilename: filename) { result in
                if case .failure(let error) = result { message = error.localizedDescription }
            }
            .alert("Load this save?", isPresented: $prompt) {
                Button("Cancel", role: .cancel) { incoming = nil }
                Button("Replace auto-resume", role: .destructive) {
                    guard let bytes = incoming else { return }
                    incoming = nil
                    if surface.restore(bytes) { dismiss() }
                    else { message = "This save could not be loaded. Your progress is unchanged." }
                }
            } message: {
                Text("Use a save from \(game.name). Cartridge imports carry your profile, location, active party, items and Pokédex, not boxed members or story scripts.")
            }
            .alert("Save transfer", isPresented: Binding(get: { message != nil }, set: { if !$0 { message = nil } })) { Button("OK") { message = nil } } message: { Text(message ?? "") }
        }
    }
    private func export(battery: Bool) {
        guard let session = surface.session else { return }
        if battery {
            guard let data = Cartridges.shared.source(game), let copy = session.patchBattery(data) else {
                message = "The party or storage has changed. Export a Retold backup to keep all changes."
                return
            }
            output = SaveFile(bytes: copy); filename = "\(game.name)-copy.sav"
        } else {
            output = SaveFile(bytes: session.save()); filename = "\(game.name).retold"
        }
        exporting = true
    }
}

private struct SaveFile: FileDocument {
    static var readableContentTypes: [UTType] { [.data] }
    let bytes: Data
    init(bytes: Data) { self.bytes = bytes }
    init(configuration: ReadConfiguration) throws {
        guard let data = configuration.file.regularFileContents else { throw CocoaError(.fileReadCorruptFile) }
        bytes = data
    }
    func fileWrapper(configuration: WriteConfiguration) throws -> FileWrapper { FileWrapper(regularFileWithContents: bytes) }
}

private struct SavePicker: UIViewControllerRepresentable {
    let finish: (Result<Data?, Error>) -> Void
    func makeCoordinator() -> Coordinator { Coordinator(finish) }
    func makeUIViewController(context: Context) -> UIDocumentPickerViewController {
        let picker = UIDocumentPickerViewController(forOpeningContentTypes: [.data], asCopy: true)
        picker.delegate = context.coordinator
        picker.shouldShowFileExtensions = true
        return picker
    }
    func updateUIViewController(_ controller: UIDocumentPickerViewController, context: Context) {}
    @MainActor final class Coordinator: NSObject, UIDocumentPickerDelegate {
        let finish: (Result<Data?, Error>) -> Void
        init(_ finish: @escaping (Result<Data?, Error>) -> Void) { self.finish = finish }
        func documentPickerWasCancelled(_ controller: UIDocumentPickerViewController) { finish(.success(nil)) }
        func documentPicker(_ controller: UIDocumentPickerViewController, didPickDocumentsAt urls: [URL]) {
            finish(Result {
                guard let url = urls.first, let size = try url.resourceValues(forKeys: [.fileSizeKey]).fileSize, size <= 524288 else { throw CocoaError(.fileReadCorruptFile) }
                return try Data(contentsOf: url)
            })
        }
    }
}
