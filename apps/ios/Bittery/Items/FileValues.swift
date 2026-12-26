import PDFKit
import QuickLook
import SwiftUI

/// The files of the open Item. A touch on one shows it, and it can be saved elsewhere.
struct FileValues: View {
	let files: [AttachmentProjection]
	@Environment(OpenedFiles.self) private var opened
	let messages: Messages
	@Environment(\.look) private var look

	var body: some View {
		VStack(alignment: .leading, spacing: 2) {
			Text(files.count == 1 ? .itemValueFile : .itemValueFiles).writing(.tiny).foregroundStyle(look.inkQuiet)
			ForEach(files, id: \.attachmentId) { file in row(file) }
		}
		.padding(.vertical, 10)
		.frame(maxWidth: .infinity, minHeight: 60, alignment: .leading)
		.overlay(alignment: .top) { look.line.frame(height: 1) }
		.padding(.leading, 16)
	}

	private func row(_ file: AttachmentProjection) -> some View {
		HStack(spacing: 0) {
			Button { Task { say(await opened.open(file)) } } label: {
				HStack(spacing: 8) {
					Text(verbatim: file.name).writing(.value).multilineTextAlignment(.leading)
					if opened.opening == file.attachmentId { Spinner() }
					else { Text(verbatim: fileSize(file.fileSize)).writing(.small).foregroundStyle(look.inkQuiet) }
					Spacer(minLength: 0)
				}
				.frame(minHeight: 44)
				.contentShape(.rect)
			}
			.buttonStyle(PressedStyle())
			Button { Task { say(await opened.save(file)) } } label: {
				Sign(.lucideDownload).foregroundStyle(look.inkQuiet).frame(width: 44, height: 44).contentShape(.rect)
			}
			.buttonStyle(PressedStyle())
			.accessibilityLabel(Text(.itemFileDownload(name: file.name)))
		}
		.disabled(opened.opening != nil)
	}

	private func say(_ problem: RuntimeErrorCode?) { if let problem { messages.problem(problem.text) } }
}

extension View {
	/// Stands above every page of an Account.
	func showing(_ opened: OpenedFiles, _ messages: Messages) -> some View {
		fullScreenCover(isPresented: Binding { opened.shown != nil || opened.document != nil } set: { if !$0 { opened.close() } }) {
			if let document = opened.document { ShownDocument(document: document, onClose: opened.close) }
			else if let file = opened.shown { QuickLook(file: file, onClose: opened.close).ignoresSafeArea() }
		}
			.fileMover(isPresented: Binding { opened.saving != nil } set: { if !$0 { opened.saved() } }, file: opened.saving) { result in
				opened.saved()
				if case .failure = result { messages.problem(.errorFileNotSaved) }
			}
			.environment(opened)
	}
}

private struct ShownDocument: View {
	let document: PDFDocument
	let onClose: () -> Void

	var body: some View {
		NavigationStack {
			Pages(document: document)
				.ignoresSafeArea(edges: .bottom)
				.toolbar {
					ToolbarItem(placement: .cancellationAction) {
						Button(action: onClose) { Image(.lucideX) }.accessibilityLabel(Text(.uiClose))
					}
				}
		}
	}

	private struct Pages: UIViewRepresentable {
		let document: PDFDocument

		func makeUIView(context: Context) -> PDFView {
			let view = PDFView()
			(view.document, view.autoScales) = (document, true)
			return view
		}

		func updateUIView(_ view: PDFView, context: Context) {}
	}
}

/// Shows a file and changes nothing in it: what somebody draws would be gone once they close it.
private struct QuickLook: UIViewControllerRepresentable {
	let file: URL
	let onClose: () -> Void

	func makeCoordinator() -> Coordinator { Coordinator(file, onClose) }

	func makeUIViewController(context: Context) -> UINavigationController {
		let preview = QLPreviewController()
		(preview.dataSource, preview.delegate) = (context.coordinator, context.coordinator)
		preview.navigationItem.leftBarButtonItem = UIBarButtonItem(
			systemItem: .close, primaryAction: UIAction { _ in context.coordinator.onClose() })
		return UINavigationController(rootViewController: preview)
	}

	func updateUIViewController(_ controller: UINavigationController, context: Context) {}

	final class Coordinator: NSObject, QLPreviewControllerDataSource, @preconcurrency QLPreviewControllerDelegate {
		let file: URL
		let onClose: () -> Void

		init(_ file: URL, _ onClose: @escaping () -> Void) { (self.file, self.onClose) = (file, onClose) }

		func numberOfPreviewItems(in controller: QLPreviewController) -> Int { 1 }

		func previewController(_ controller: QLPreviewController, previewItemAt index: Int) -> any QLPreviewItem { file as NSURL }

		func previewController(_ controller: QLPreviewController, editingModeFor item: any QLPreviewItem) -> QLPreviewItemEditingMode { .disabled }
	}
}
