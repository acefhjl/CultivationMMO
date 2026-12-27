import SwiftUI
import UIKit
import UniformTypeIdentifiers

/// A permanent presentation anchor in the library. Files dismisses itself and can
/// deliver the URL *after* dismissal. Neither event should have to wait for the other.
struct CartridgePicker: UIViewControllerRepresentable {
    let request: Int
    let store: Cartridges
    let onFinish: (Result<Game?, Error>) -> Void

    func makeCoordinator() -> Coordinator { Coordinator(self) }
    func makeUIViewController(context: Context) -> UIViewController { UIViewController() }

    func updateUIViewController(_ presenter: UIViewController, context: Context) {
        let coordinator = context.coordinator
        let previous = coordinator.library.request
        coordinator.library = self
        // One presentation per tap, not per SwiftUI update. Cancelling or swiping
        // down needs no flag reset, even if Files sends no delegate callback.
        guard request != previous else { return }

        // Providers may report generic data. The engine checks the actual contents.
        let cartridges = ["gb", "gbc", "gba"].compactMap { UTType(filenameExtension: $0) }
        let picker = UIDocumentPickerViewController(forOpeningContentTypes: [.data, .zip] + cartridges, asCopy: true)
        picker.allowsMultipleSelection = false
        picker.shouldShowFileExtensions = true
        picker.delegate = coordinator
        coordinator.active = picker
        presenter.present(picker, animated: true)
    }

    @MainActor
    final class Coordinator: NSObject, UIDocumentPickerDelegate {
        var library: CartridgePicker
        weak var active: UIDocumentPickerViewController?

        init(_ library: CartridgePicker) { self.library = library }

        func documentPickerWasCancelled(_ controller: UIDocumentPickerViewController) {
            if active === controller { active = nil }
        }

        func documentPicker(_ controller: UIDocumentPickerViewController, didPickDocumentsAt urls: [URL]) {
            guard active === controller else { return }
            active = nil
            let request = library.request
            // Read the local copy while Files still guarantees access. Start the
            // import here, never in a sheet's onDismiss or a view lifecycle hook.
            let file = Result {
                guard let url = urls.first else { throw CocoaError(.fileReadUnknown) }
                return try Data(contentsOf: url, options: .mappedIfSafe)
            }
            Task { @MainActor in
                let result: Result<Game?, Error>
                do { result = .success(try await library.store.add(file.get())) }
                catch { result = .failure(error) }

                // Only the next presentation (game or alert) needs to wait for
                // UIKit. If Files has already gone away, deliver immediately.
                // UIKit can still run a completion when it declines to queue
                // the animation. Never launch twice or interrupt a newer pick.
                var delivered = false
                let finish = {
                    guard !delivered, self.library.request == request else { return }
                    delivered = true
                    self.library.onFinish(result)
                }
                if controller.isBeingDismissed, let transition = controller.transitionCoordinator,
                   transition.animate(alongsideTransition: nil, completion: { _ in finish() }) {
                    return
                }
                if controller.presentingViewController != nil && !controller.isBeingDismissed {
                    controller.dismiss(animated: true, completion: finish)
                } else {
                    finish()
                }
            }
        }
    }
}
