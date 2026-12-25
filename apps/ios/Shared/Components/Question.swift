import SwiftUI

extension View {
	/// Asks before something happens that nobody can take back, on a sheet that follows the finger.
	/// Whatever comes next opens in `onDismiss`, because iOS shows no sheet while another one goes.
	func question(
		isPresented: Binding<Bool>, onDismiss: (() -> Void)? = nil, @ViewBuilder content: @escaping () -> some View
	) -> some View {
		sheet(isPresented: isPresented, onDismiss: onDismiss) { BottomSheet(content: content) }
	}

	/// The same, out of the button that asks.
	func question(
		isPresented: Binding<Bool>, from source: String, in space: Namespace.ID, @ViewBuilder content: @escaping () -> some View
	) -> some View {
		sheet(isPresented: isPresented) { BottomSheet(content: content).growing(from: source, in: space) }
	}
}

/// A sheet that is as high as what is on it.
struct BottomSheet<Content: View>: View {
	@ViewBuilder let content: () -> Content
	@State private var height: CGFloat = 240
	@Environment(\.messages) private var messages

	var body: some View {
		ScrollView {
			VStack(alignment: .leading, spacing: 0) {
				content()
				// It would stand behind the sheet otherwise.
				if let message = messages?.shown, message.isProblem { Problem(message.text).padding(.top, 14) }
			}
				.padding(.init(top: 24, leading: 20, bottom: 16, trailing: 20))
				.onGeometryChange(for: CGFloat.self) { $0.size.height } action: { height = $0 }
		}
		.scrollBounceBehavior(.basedOnSize)
		.presentationDetents([.height(height)])
		.sheetGround()
		.bitteryLook()
	}
}

struct Question<Content: View>: View {
	let title: LocalizedStringResource
	var text: LocalizedStringResource?
	/// Says what it does, never "OK".
	let confirm: LocalizedStringResource
	var cancel: LocalizedStringResource?
	var isDangerous = false
	/// What is going on. The question cannot be left meanwhile.
	var busy: LocalizedStringResource?
	let onConfirm: () -> Void
	@ViewBuilder let content: () -> Content
	@Environment(\.dismiss) private var dismiss
	@Environment(\.look) private var look
	@Environment(\.dynamicTypeSize) private var typeSize

	var body: some View {
		Text(title).writing(.lead).accessibilityAddTraits(.isHeader)
		if let text { Text(text).writing(.row).foregroundStyle(look.inkSoft).padding(.top, 6) }
		VStack(alignment: .leading, spacing: 12, content: content).padding(.top, 14)
		let ways = typeSize.isAccessibilitySize ? AnyLayout(VStackLayout(spacing: 8)) : AnyLayout(HStackLayout(spacing: 8))
		ways {
			if let cancel {
				Button { dismiss() } label: { Text(cancel) }.bitteryButton(.normal, .wide).disabled(busy != nil)
			}
			Button(action: onConfirm) { Text(confirm) }
				.bitteryButton(isDangerous ? .danger : .main, .wide, busy: busy)
		}
		.padding(.top, 20)
		.interactiveDismissDisabled(busy != nil)
	}
}
