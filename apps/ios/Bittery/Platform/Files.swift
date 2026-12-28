import Foundation
import PDFKit
import UniformTypeIdentifiers

/// A file that somebody chose. It is read where it lies: no copy of it stays in the app.
final class ChosenFile: Sendable {
	let name: String
	let size: Int
	let type: String
	private let handle: FileHandle
	private let url: URL
	private let isScoped: Bool

	/// `nil` when it cannot be read.
	init?(_ url: URL) {
		isScoped = url.startAccessingSecurityScopedResource()
		self.url = url
		guard let handle = try? FileHandle(forReadingFrom: url),
			let size = try? handle.seekToEnd(), size > 0
		else {
			if isScoped { url.stopAccessingSecurityScopedResource() }
			return nil
		}
		self.handle = handle
		self.size = Int(size)
		name = url.lastPathComponent
		type = UTType(filenameExtension: url.pathExtension)?.preferredMIMEType ?? anyType
	}

	deinit {
		try? handle.close()
		if isScoped { url.stopAccessingSecurityScopedResource() }
	}

	/// Whoever gets it closes it. It begins at the start, also for a second try.
	func descriptor() -> Int32? {
		guard (try? handle.seek(toOffset: 0)) != nil else { return nil }
		let copy = dup(handle.fileDescriptor)
		return copy < 0 ? nil : copy
	}
}

private let anyType = "application/octet-stream"

/// The size of a file in the unit that says most.
func fileSize(_ bytes: Int) -> String { Int64(bytes).formatted(.byteCount(style: .memory)) }

/// The one file of an Item that is open, or the Emergency Kit on its way out. It has to lie in a folder, because Quick
/// Look and the dialog for saving read only from there. The folder is unreadable while the phone is locked and in no
/// backup, and it is emptied once somebody closes the file, with the next Lock, and when the app starts.
@MainActor @Observable
final class OpenedFiles {
	/// A document that is shown from the memory. Quick Look would keep a second copy of it where nobody but iOS can
	/// delete it, if the app ends meanwhile.
	private(set) var document: PDFDocument?
	private(set) var opening: String?
	/// Quick Look shows it as long as it is here.
	var shown: URL? { didSet { if shown == nil, oldValue != nil { empty() } } }
	/// The dialog of the system takes it to where somebody wants to have it.
	private(set) var saving: URL?
	private let core: any CoreClient
	private let folder: URL
	nonisolated static let place = URL.applicationSupportDirectory.appending(path: "Opened", directoryHint: .isDirectory)

	init(core: any CoreClient, folder: URL = place) { (self.core, self.folder) = (core, folder) }

	/// The app can end while a file is open. This comes before anybody unlocks.
	nonisolated static func emptyAtStart(_ folder: URL = place) { empty(folder) }

	/// Answers what went wrong.
	func open(_ file: AttachmentProjection) async -> RuntimeErrorCode? {
		await fetch(file) { url in
			guard url.pathExtension.lowercased() == "pdf", let content = try? Data(contentsOf: url), let document = PDFDocument(data: content)
			else { return shown = url }
			empty()
			self.document = document
		}
	}

	func close() { (shown, document) = (nil, nil) }

	func save(_ file: AttachmentProjection) async -> RuntimeErrorCode? { await fetch(file) { saving = $0 } }

	func saved() {
		saving = nil
		empty()
	}

	/// Nothing of it stays, whoever looks at it.
	func forget() { (opening, shown, document, saving) = (nil, nil, nil, nil); empty() }

	private func fetch(_ file: AttachmentProjection, _ done: (URL) -> Void) async -> RuntimeErrorCode? {
		if opening != nil { return nil }
		opening = file.attachmentId
		defer { if opening == file.attachmentId { opening = nil } }
		guard let url = Self.make(file.name, in: folder) else { return .sinkFailure }
		let descriptor = Darwin.open(url.path, O_WRONLY)
		if descriptor < 0 { return .sinkFailure }
		let request = RuntimeRequest.downloadAttachment(accountId: file.accountId, attachmentId: file.attachmentId)
		let outcome = await core.request(request, file: descriptor)
		// It locked meanwhile, or somebody left.
		if opening != file.attachmentId {
			empty()
			return nil
		}
		if case .failed(let error) = outcome {
			empty()
			return error.code
		}
		done(url)
		return nil
	}

	/// What the app has made itself, for the dialog that takes it to where somebody wants to have it.
	nonisolated static func put(_ content: Data, named name: String, in folder: URL = place) -> URL? {
		guard let url = make(name, in: folder) else { return nil }
		do {
			let file = try FileHandle(forWritingTo: url)
			try file.write(contentsOf: content)
			try file.close()
			return url
		} catch {
			empty(folder)
			return nil
		}
	}

	private nonisolated static func make(_ name: String, in folder: URL) -> URL? {
		do {
			empty(folder)
			try FileManager.default.createDirectory(
				at: folder, withIntermediateDirectories: true, attributes: [.protectionKey: FileProtectionType.complete])
			var values = URLResourceValues()
			values.isExcludedFromBackup = true
			var folder = folder
			try folder.setResourceValues(values)
			// A name is no path, whoever wrote it.
			let safe = name.split(whereSeparator: { "/:\0".contains($0) }).last.map(String.init) ?? ""
			let url = folder.appending(path: safe.isEmpty || safe.hasPrefix(".") ? "file" + safe : safe, directoryHint: .notDirectory)
			let attributes: [FileAttributeKey: Any] = [.protectionKey: FileProtectionType.complete, .posixPermissions: 0o600]
			return FileManager.default.createFile(atPath: url.path, contents: nil, attributes: attributes) ? url : nil
		} catch {
			return nil
		}
	}

	private func empty() { Self.empty(folder) }

	nonisolated static func empty(_ folder: URL = place) { try? FileManager.default.removeItem(at: folder) }
}
