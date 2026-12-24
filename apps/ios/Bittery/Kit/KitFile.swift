import CoreImage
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
		if file.pathExtension.lowercased() == "pdf" { return PDFDocument(url: file).flatMap(codeOnFirstPage) }
		guard let bytes = try? handle.read(upToCount: maxTextBytes) else { return nil }
		return code(inText: String(decoding: bytes, as: UTF8.self))
	}

	/// What Core writes begins like this, wherever it stands.
	static func code(inText text: String) -> String? {
		text.firstMatch(of: /bittery:emergency-kit\?\S+/).map { String($0.output) }
	}

	private static func codeOnFirstPage(_ document: PDFDocument) -> String? {
		guard let page = document.page(at: 0) else { return nil }
		let size = page.bounds(for: .mediaBox).size
		// So that every square of the code is several pixels wide.
		let picture = page.thumbnail(of: CGSize(width: size.width * 3, height: size.height * 3), for: .mediaBox)
		guard let image = picture.cgImage else { return nil }
		// Vision finds nothing in a simulator, and this reads the same codes.
		let reader = CIDetector(ofType: CIDetectorTypeQRCode, context: nil, options: [CIDetectorAccuracy: CIDetectorAccuracyHigh])
		return reader?.features(in: CIImage(cgImage: image)).lazy.compactMap { ($0 as? CIQRCodeFeature)?.messageString }.first
	}
}
