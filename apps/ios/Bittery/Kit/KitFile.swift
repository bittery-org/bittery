import Foundation
import PDFKit

/// What the file of a kit says. It is read where it lies: no copy of it stays on this iPhone. Core decides
/// whether the text is a kit.
enum KitFile {
	/// Far more than a kit that was saved as text.
	private static let maxTextBytes = 64 * 1024

	/// `nil` if it is no kit that Bittery made.
	static func text(in file: URL) async -> String? {
		let isScoped = file.startAccessingSecurityScopedResource()
		defer { if isScoped { file.stopAccessingSecurityScopedResource() } }
		guard let handle = try? FileHandle(forReadingFrom: file) else { return nil }
		defer { try? handle.close() }
		if file.pathExtension.lowercased() == "pdf" { return PDFDocument(url: file).flatMap(keywords) }
		guard let bytes = try? handle.read(upToCount: maxTextBytes) else { return nil }
		return code(inText: String(decoding: bytes, as: UTF8.self))
	}

	/// What Core writes begins like this, wherever it stands.
	static func code(inText text: String) -> String? {
		text.firstMatch(of: /bittery:emergency-kit\?\S+/).map { String($0.output) }
	}

	/// Every sheet that Bittery makes has it in its keywords. Nobody reads the picture of the code: iOS writes what
	/// is in one into the log of the system.
	private static func keywords(of document: PDFDocument) -> String? {
		let keywords = document.documentAttributes?[PDFDocumentAttribute.keywordsAttribute]
		let text = (keywords as? [String])?.joined(separator: " ") ?? keywords as? String
		return text.flatMap(code(inText:))
	}
}
