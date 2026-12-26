import SwiftUI
import UIKit

/// What is in the picture of a service, and how a tile shows it best. The same as on the Web.
struct PictureLook: Hashable, Sendable {
	/// `own` brings its own square and fills the tile. A `mark` lies on a ground in its own colour, `dark` and
	/// `light` marks have no colour and follow the theme.
	enum Kind { case own, mark, dark, light }

	private static let side = 48
	/// The largest tile that a small picture still fills without getting blurred.
	private static let shownAt = 28.0

	let kind: Kind
	/// A bright square of its own, which would dazzle in the dark.
	let isPale: Bool
	let hue: Double
	/// How strongly the ground takes the hue. Nothing if the mark has many colours.
	let tint: Double
	/// Width and place inside the tile, from 0 to 1.
	let size: Double
	let left: Double
	let top: Double
	/// How much brighter a deep colour has to be on a dark tile.
	let brightness: Double

	init?(_ image: CGImage) {
		let side = Self.side
		var bytes = [UInt8](repeating: 0, count: side * side * 4)
		let isDrawn = bytes.withUnsafeMutableBytes { memory in
			guard let context = CGContext(
				data: memory.baseAddress, width: side, height: side, bitsPerComponent: 8, bytesPerRow: side * 4,
				space: CGColorSpace(name: CGColorSpace.sRGB)!, bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)
			else { return false }
			context.draw(image, in: CGRect(x: 0, y: 0, width: side, height: side))
			return true
		}
		guard isDrawn else { return nil }
		self.init(premultiplied: bytes, originalWidth: Double(image.width))
	}

	/// A square of 48, RGBA, with the colours multiplied by their opacity.
	init?(premultiplied bytes: [UInt8], originalWidth: Double) {
		let side = Self.side
		func alpha(_ x: Int, _ y: Int) -> Int { Int(bytes[(y * side + x) * 4 + 3]) }
		var (left, top, right, bottom, count) = (side, side, 0, 0, 0.0)
		var (light, colour, hueX, hueY) = (0.0, 0.0, 0.0, 0.0)
		for y in 0..<side {
			for x in 0..<side where alpha(x, y) >= 40 {
				let at = (y * side + x) * 4
				let opacity = Double(bytes[at + 3]) / 255
				let (r, g, b) = (Double(bytes[at]) / opacity, Double(bytes[at + 1]) / opacity, Double(bytes[at + 2]) / opacity)
				let high = max(r, g, b)
				let chroma = high - min(r, g, b)
				let angle = chroma == 0 ? 0 : Self.hue(r, g, b, high, chroma)
				(left, right) = (min(left, x), max(right, x + 1))
				(top, bottom) = (min(top, y), max(bottom, y + 1))
				count += 1
				light += r * 0.3 + g * 0.59 + b * 0.11
				colour += chroma
				hueX += cos(angle) * chroma
				hueY += sin(angle) * chroma
			}
		}
		guard count > 0 else { return nil }
		light /= count
		let averageColour = colour / count
		let (width, height) = (Double(right - left), Double(bottom - top))
		let (whole, middle) = (Double(side), side / 2)
		let corners = [(middle, 1), (1, middle), (middle, side - 2), (side - 2, middle), (5, 5), (side - 6, 5)]
		let fills = width > whole * 0.94 && height > whole * 0.94 && corners.allSatisfy { alpha($0.0, $0.1) > 200 }
		kind = fills ? .own : averageColour >= 26 ? .mark : light < 90 ? .dark : light > 190 ? .light : .mark
		// Marks get one optical size: long ones may be wider, small pictures never grow beyond their pixels.
		let wanted = width / height > 1.7 ? 0.74 : count / (width * height) > 0.74 ? 0.66 : 0.6
		size = fills ? 1.02 : min(wanted * whole / max(width, height), originalWidth / Self.shownAt)
		isPale = fills && light > 205
		// The hue wheel of OKLCH starts about 30 degrees later.
		hue = (atan2(hueY, hueX) * 180 / .pi + 390).truncatingRemainder(dividingBy: 360)
		tint = hypot(hueX, hueY) / max(1, colour) > 0.8 ? 0.02 : 0
		self.left = 0.5 - Double(left + right) / 2 / whole * size
		self.top = 0.5 - Double(top + bottom) / 2 / whole * size
		brightness = kind == .mark && light < 112 ? min(3, 138 / light) : 1
	}

	private static func hue(_ r: Double, _ g: Double, _ b: Double, _ high: Double, _ chroma: Double) -> Double {
		let sixth =
			high == r ? ((g - b) / chroma + 6).truncatingRemainder(dividingBy: 6)
			: high == g ? (b - r) / chroma + 2 : (r - g) / chroma + 4
		return sixth * .pi / 3
	}
}

struct Picture: Sendable {
	let image: UIImage
	let look: PictureLook
}

/// A few bytes can describe a picture that fills the memory, and iOS ends the extension for that. So this looks at the
/// measures first and draws none larger than a tile needs.
func smallImage(_ data: Data) -> UIImage? {
	let (largest, shown) = (2048, 256)
	guard let source = CGImageSourceCreateWithData(data as CFData, [kCGImageSourceShouldCache: false] as CFDictionary),
		let about = CGImageSourceCopyPropertiesAtIndex(source, 0, nil) as? [CFString: Any],
		let width = about[kCGImagePropertyPixelWidth] as? Int, let height = about[kCGImagePropertyPixelHeight] as? Int,
		(1...largest).contains(width), (1...largest).contains(height),
		let image = CGImageSourceCreateThumbnailAtIndex(source, 0, [
			kCGImageSourceCreateThumbnailFromImageAlways: true, kCGImageSourceCreateThumbnailWithTransform: true,
			kCGImageSourceThumbnailMaxPixelSize: min(shown, max(width, height)),
		] as CFDictionary)
	else { return nil }
	return UIImage(cgImage: image)
}

/// The marks of websites, from the own Server and from nobody else. They stay in memory: on the disk they would
/// tell without a password where somebody has Accounts.
@MainActor
final class Pictures {
	/// As many as Android keeps.
	private static let mostKnown = 400
	/// Without one nobody is asked, whatever page it is.
	private let iconServer: String?
	private var known: [String: Picture?] = [:]
	private var loading: [String: Task<Picture?, Never>] = [:]
	private var chosen: [String: UIImage] = [:]
	private let core: any CoreClient

	/// `AccountStatus.iconServer`
	init(core: any CoreClient, iconServer: String?) {
		(self.core, self.iconServer) = (core, iconServer)
	}

	/// What is known already, so that a row that comes back does not blink.
	subscript(website: String) -> Picture? { known[website] ?? nil }

	func load(_ website: String) async -> Picture? {
		guard let iconServer else { return nil }
		if let picture = known[website] { return picture }
		let task = loading[website] ?? Task { [core] in await Self.fetch(website, iconServer, core) }
		loading[website] = task
		let picture = await task.value
		if known.count >= Self.mostKnown { known = [:] }
		(known[website], loading[website]) = (.some(picture), nil)
		return picture
	}

	/// The own picture of a Vault or a Team. Its address changes with it.
	func own(_ url: String) async -> UIImage? {
		if let picture = chosen[url] { return picture }
		let picture = await core.picture(url).flatMap(smallImage)
		if let picture { chosen[url] = picture }
		return picture
	}

	private nonisolated static func fetch(_ website: String, _ serverUrl: String, _ core: any CoreClient) async -> Picture? {
		guard let url = URL(string: serverUrl)?.appending(components: "favicon", website).appending(queryItems: [.init(name: "size", value: "64")]),
			let data = await core.picture(url.absoluteString), let image = smallImage(data), let pixels = image.cgImage,
			let look = PictureLook(pixels)
		else { return nil }
		return Picture(image: image, look: look)
	}
}

extension AccountStatus {
	/// The Server that has the marks of websites, or nothing if the person does not want them on this Device.
	var iconServer: String? { hidesWebsiteIcons ? nil : displayIdentity?.serverUrl }
}

extension EnvironmentValues {
	@Entry var pictures: Pictures?
}
