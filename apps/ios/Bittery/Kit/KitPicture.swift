import SwiftUI

/// The top of the sheet as it lies in the drawer, with the key that somebody has to type. It is paper, so it is
/// white in the dark too, and as a picture it does not grow with the text of the phone.
struct KitPicture: View {
	let asked: PrintedKey
	/// The start of the key, if the Server knows it: whoever has two kits sees which one it is.
	var begins: String?
	private let look = Look.light

	var body: some View {
		VStack(alignment: .leading, spacing: 0) {
			HStack(spacing: 10) {
				Image(.logoSign).resizable().frame(width: 18.6, height: 24).foregroundStyle(look.brand)
				Text(.kit).writing(.lead.with { $0.size = 18 })
			}
			.padding(.leading, 10)
			.padding(.bottom, 12)
			key(.secret, .kitSecretKey, begins.map { "\($0)-••••••-…" } ?? "A3-••••••-••••••-…", .kitSecretKeyUse)
			key(.recovery, .kitRecoveryKey, "R1-••••••-••••••-…", .kitRecoveryKeyUse)
		}
		.padding(.init(top: 24, leading: 12, bottom: 34, trailing: 12))
		.frame(width: 304)
		.surface(.inner, look.leaf, look.shadowLeaf)
		.rotationEffect(.degrees(-2))
		.padding(.top, 12)
		.environment(\.look, look)
		.foregroundStyle(look.ink)
		.dynamicTypeSize(.large)
		.frame(maxWidth: .infinity)
		.frame(height: asked == .secret ? 184 : 276, alignment: .top)
		// Nothing below 72 % of it is needed, so it fades into the page.
		.mask {
			LinearGradient(
				stops: [.init(color: .black, location: 0.72), .init(color: .clear, location: 1)], startPoint: .top, endPoint: .bottom)
		}
		.accessibilityHidden(true)
	}

	@ViewBuilder private func key(_ kind: PrintedKey, _ name: LocalizedStringResource, _ key: String, _ use: LocalizedStringResource) -> some View {
		if kind == asked { self.key(name, key, use).surface(.inner, look.brand.opacity(0.13), look.shadowRing) }
		else { self.key(name, key, use).opacity(0.4) }
	}

	private func key(_ name: LocalizedStringResource, _ key: String, _ use: LocalizedStringResource) -> some View {
		VStack(alignment: .leading, spacing: 0) {
			Text(name).writing(.tiny.with { ($0.size, $0.weight) = (12, 600) })
			Text(verbatim: key).writing(.secret.medium.with { $0.size = 13 }).padding(.vertical, 3)
			Text(use).writing(.tiny.with { $0.size = 11 }).foregroundStyle(look.inkSoft)
		}
		.padding(10)
		.frame(maxWidth: .infinity, alignment: .leading)
	}
}
