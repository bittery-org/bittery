import SwiftUI
import UniformTypeIdentifiers

/// One key of the kit: from the camera, from a file, or typed. It does not know what the key is for.
struct KeyForm: View {
	let kind: PrintedKey
	let label: LocalizedStringResource
	@Binding var key: String
	/// How the key begins, if the Server knows it.
	var begins: String?
	let error: LocalizedStringResource?
	let isReading: Bool
	/// Answers whether the text of a code is a kit.
	let onCode: (String) async -> Bool
	let onFile: (URL) -> Void
	let onNext: () -> Void
	@State private var isScanning = false
	@State private var isChoosing = false
	@Environment(\.look) private var look

	var body: some View {
		VStack(alignment: .leading, spacing: 0) {
			if key.isEmpty {
				scan(.kitScanSheet).mainButton()
				Text(.outsideOr).writing(.small).foregroundStyle(look.inkQuiet)
					.frame(maxWidth: .infinity)
					.padding(.vertical, 10)
			}
			KeyField(label: label, kind: kind, key: $key, hint: hint, error: error)
				.submitLabel(.continue)
				.onSubmit(onNext)
			VStack(spacing: 0) {
				Button { isChoosing = true } label: {
					Label { Text(.kitOpenFile) } icon: { Sign(.lucideFileUp, size: 16) }.frame(maxWidth: .infinity)
				}
				.bitteryButton(busy: isReading ? .kitReadBusy : nil)
				if !key.isEmpty { scan(.kitScan).bitteryButton() }
			}
			.padding(.top, 8)
			Button(action: onNext) { Text(.outsideContinue) }
				.mainButton()
				.disabled(missing > 0)
				.padding(.top, 8)
		}
		.question(isPresented: $isScanning) {
			CodeScanner { code in
				let isKit = await onCode(code)
				if isKit { isScanning = false }
				return isKit
			}
		}
		.fileImporter(isPresented: $isChoosing, allowedContentTypes: [.pdf, .plainText]) { file in
			if case .success(let file) = file { onFile(file) }
		}
		.sensoryFeedback(.success, trigger: missing == 0) { _, isComplete in isComplete }
	}

	private var missing: Int { kind.missing(in: key) }

	private var hint: LocalizedStringResource? {
		if key.isEmpty { return begins.map { .signInKeyBegins(hint: $0) } }
		return missing > 0 ? .uiKeyMissing(count: "\(missing)") : .uiKeyComplete
	}

	private func scan(_ text: LocalizedStringResource) -> some View {
		Button { isScanning = true } label: {
			Label { Text(text) } icon: { Sign(.lucideCamera, size: 16) }.frame(maxWidth: .infinity)
		}
	}
}
