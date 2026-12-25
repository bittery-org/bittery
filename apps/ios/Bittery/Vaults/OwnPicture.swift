import SwiftUI
import UIKit

/// A picture that somebody has chosen. It is drawn anew, so that it is small enough and does not say where it was taken.
struct OwnPicture: Equatable {
	private static let side = 512.0
	let image: UIImage
	/// As Core sends it.
	let text: String

	init?(_ data: Data) {
		guard let source = CGImageSourceCreateWithData(data as CFData, nil),
			let small = CGImageSourceCreateThumbnailAtIndex(source, 0, [
				kCGImageSourceCreateThumbnailFromImageAlways: true, kCGImageSourceCreateThumbnailWithTransform: true,
				kCGImageSourceThumbnailMaxPixelSize: Self.side * 2,
			] as CFDictionary)
		else { return nil }
		let whole = CGSize(width: small.width, height: small.height)
		let side = min(Self.side, min(whole.width, whole.height))
		if side < 1 { return nil }
		let scale = side / min(whole.width, whole.height)
		let size = CGSize(width: whole.width * scale, height: whole.height * scale)
		let format = UIGraphicsImageRendererFormat()
		format.scale = 1
		// The middle of it, as a square.
		image = UIGraphicsImageRenderer(size: CGSize(width: side, height: side), format: format).image { _ in
			UIImage(cgImage: small).draw(in: CGRect(x: (side - size.width) / 2, y: (side - size.height) / 2, width: size.width, height: size.height))
		}
		guard let bytes = image.pngData() else { return nil }
		text = bytes.base64EncodedString()
	}
}
