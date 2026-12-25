import CoreImage.CIFilterBuiltins
import SwiftUI
import UIKit
import UniformTypeIdentifiers

/// The Emergency Kit as a file. It exists in memory only: where it lies afterwards is what somebody chooses.
struct KitPaper: FileDocument {
	static let readableContentTypes = [UTType.pdf]
	/// In points. What is printed fits on A4 and on Letter, whichever paper lies in the printer.
	private static let side: CGFloat = 64
	private static let codeSize: CGFloat = 116
	let data: Data

	/// `name` says whose kit it is, and `code` is what Core says about it in one line.
	init(kit: EmergencyKit, name: String, code: String?) {
		let printsOnLetter = ["US", "CA", "MX", "PH", "CL", "CO", "VE"].contains(Locale.current.region?.identifier ?? "")
		let paper = CGRect(origin: .zero, size: printsOnLetter ? CGSize(width: 612, height: 792) : CGSize(width: 595.28, height: 841.89))
		let format = UIGraphicsPDFRendererFormat()
		// Bittery on the Web finds the kit in the keywords.
		format.documentInfo = [
			kCGPDFContextTitle as String: String(localized: .kit), kCGPDFContextKeywords as String: [code].compactMap(\.self),
			kCGPDFContextCreator as String: "Bittery",
		]
		data = UIGraphicsPDFRenderer(bounds: paper, format: format).pdfData { context in
			context.beginPage()
			Self.draw(kit, name, code, on: paper)
		}
	}

	init(configuration _: ReadConfiguration) throws { throw CocoaError(.featureUnsupported) }

	func fileWrapper(configuration _: WriteConfiguration) -> FileWrapper { FileWrapper(regularFileWithContents: data) }

	@MainActor func print() {
		let printer = UIPrintInteractionController.shared
		printer.printingItem = data
		printer.present(animated: true)
	}

	/// Whoever types it leaves out the `https://`.
	static func address(_ serverUrl: String) -> String {
		var address = serverUrl.hasPrefix("https://") ? String(serverUrl.dropFirst(8)) : serverUrl
		if address.hasSuffix("/") { address.removeLast() }
		return address
	}

	private static func draw(_ kit: EmergencyKit, _ name: String, _ code: String?, on paper: CGRect) {
		let width = paper.width - 2 * side
		let gray = UIColor(white: 0.32, alpha: 1)
		var y: CGFloat = 64
		func write(
			_ text: String, _ font: UIFont = .systemFont(ofSize: 10.5), color: UIColor = .black, x: CGFloat = side, room: CGFloat? = nil,
			line: CGFloat = 1.3
		) {
			let paragraph = NSMutableParagraphStyle()
			paragraph.lineHeightMultiple = line
			let words = NSAttributedString(string: text, attributes: [.font: font, .foregroundColor: color, .paragraphStyle: paragraph])
			let size = CGSize(width: room ?? width, height: .greatestFiniteMagnitude)
			let height = words.boundingRect(with: size, options: .usesLineFragmentOrigin, context: nil).height
			words.draw(with: CGRect(x: x, y: y, width: size.width, height: height), options: .usesLineFragmentOrigin, context: nil)
			y += height
		}
		UIImage(resource: .logoSign).withTintColor(.black).draw(in: CGRect(x: side, y: y, width: 26.4, height: 34))
		y += 3
		write(String(localized: .kit), .boldSystemFont(ofSize: 22), x: side + 38, line: 1)
		y += 18
		for text in [name, address(kit.serverUrl), String(localized: .kitFileMade(date: Date.now.formatted(date: .long, time: .omitted)))] {
			write(text, .systemFont(ofSize: 11), color: gray)
		}
		y += 22
		let keys: [(LocalizedStringResource, String?, LocalizedStringResource)] = [
			(.kitSecretKey, kit.secretKey, .kitFileSecretKey), (.kitRecoveryKey, kit.recoveryKey, .kitFileRecoveryKey),
		]
		for case (let label, let key?, let use) in keys {
			let top = y
			y += 14
			write(String(localized: label), .boldSystemFont(ofSize: 12), x: side + 18)
			y += 4
			// It breaks only between two groups.
			write(key.replacing("-", with: "-\u{200B}"), .monospacedSystemFont(ofSize: 17, weight: .bold), x: side + 18, room: width - 36)
			y += 4
			write(String(localized: use), .systemFont(ofSize: 10), color: gray, x: side + 18, room: width - 36)
			y += 14
			let frame = UIBezierPath(roundedRect: CGRect(x: side, y: top, width: width, height: y - top), cornerRadius: 12)
			UIColor(white: 0.55, alpha: 1).setStroke()
			frame.stroke()
			y += 14
		}
		y += 6
		write(String(localized: .kitFilePassword), .boldSystemFont(ofSize: 12))
		write(String(localized: .kitFilePasswordUse), .systemFont(ofSize: 10), color: gray)
		y += 30
		gray.setFill()
		UIRectFill(CGRect(x: side, y: y, width: width, height: 0.8))
		y += 24
		let picture = code.flatMap(codePicture)
		if let picture {
			UIGraphicsGetCurrentContext()?.interpolationQuality = .none
			picture.draw(in: CGRect(x: paper.width - side - codeSize, y: y, width: codeSize, height: codeSize))
		}
		var advice: [LocalizedStringResource] = [.kitFileKeep, .kitFileDanger, .kitFileLost]
		if picture != nil { advice.append(.kitFileCode) }
		for text in advice {
			write(String(localized: text), room: width - (picture == nil ? 0 : codeSize + 28))
			y += 7
		}
	}

	static func codePicture(_ text: String) -> UIImage? {
		let code = CIFilter.qrCodeGenerator()
		(code.message, code.correctionLevel) = (Data(text.utf8), "M")
		guard let image = code.outputImage, let pixels = CIContext().createCGImage(image, from: image.extent) else { return nil }
		return UIImage(cgImage: pixels)
	}
}
