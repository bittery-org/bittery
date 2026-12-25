import SwiftUI

/// What only a newer iOS can do. An older one keeps its own way, so nobody else has to ask which one it is.
extension View {
	/// The bar for the thumb steps back while somebody reads on.
	@ViewBuilder func shrinkingTabBar() -> some View {
		if #available(iOS 26, *) { tabBarMinimizeBehavior(.onScrollDown) } else { self }
	}

	/// The search is ready to write in with one touch. `searchField` does the same where the system does not.
	@ViewBuilder func searchOpensWriting() -> some View {
		if #available(iOS 26, *) { tabViewSearchActivation(.searchTabSelection) } else { self }
	}

	/// The newer iOS puts the field beside the bar for the thumb.
	@ViewBuilder func searchField(text: Binding<String>, isWriting: Binding<Bool>, prompt: Text) -> some View {
		if #available(iOS 26, *) {
			searchable(text: text, prompt: prompt)
		} else {
			searchable(text: text, isPresented: isWriting, placement: .navigationBarDrawer(displayMode: .always), prompt: prompt)
		}
	}

	/// Whatever scrolls away ends at the bars, and nobody reads it through them.
	@ViewBuilder func solidEdges() -> some View {
		if #available(iOS 26, *) { scrollEdgeEffectStyle(.hard, for: .vertical) } else { self }
	}

	/// A sheet stands on the glass of the system. Where there is none it has the ground of the design.
	func sheetGround() -> some View { modifier(SheetGround()) }

	/// A sheet comes out of the button that opened it, and goes back into it.
	@ViewBuilder func growing(from source: String, in space: Namespace.ID) -> some View {
		if #available(iOS 26, *) { navigationTransition(.zoom(sourceID: source, in: space)) } else { self }
	}

	/// For what floats above everything else.
	@ViewBuilder func floating(_ shape: some InsettableShape) -> some View {
		if #available(iOS 26, *) { glassEffect(.regular, in: shape) } else { modifier(Floating(shape: shape)) }
	}

	/// The button in a bar that keeps what somebody has written.
	@ViewBuilder func savingButton() -> some View {
		if #available(iOS 26, *) { buttonStyle(.glassProminent) } else { fontWeight(.semibold) }
	}

	/// The one button of a page before the app.
	func mainButton(busy: LocalizedStringResource? = nil) -> some View { modifier(MainButton(busy: busy)) }
}

private struct Floating<S: InsettableShape>: ViewModifier {
	let shape: S
	@Environment(\.look) private var look

	func body(content: Content) -> some View { content.surface(shape, look.lift, look.shadowRaise) }
}

private struct SheetGround: ViewModifier {
	@Environment(\.look) private var look

	func body(content: Content) -> some View {
		// Words stand on it, so what lies behind is hardly there.
		if #available(iOS 26, *) { content.presentationBackground(.thickMaterial) } else {
			content.presentationBackground { look.sheet }.presentationCornerRadius(Sizes.radiusBox)
		}
	}
}

private struct MainButton: ViewModifier {
	let busy: LocalizedStringResource?

	func body(content: Content) -> some View {
		if #available(iOS 26, *) {
			content.buttonStyle(MainGlass(isBusy: busy != nil))
				.allowsHitTesting(busy == nil)
				.accessibilityLabel(busy.map { Text($0) } ?? Text(verbatim: ""), isEnabled: busy != nil)
		} else {
			content.bitteryButton(.main, .wide, busy: busy)
		}
	}
}

/// The glass is the one of the system, in the violet of Bittery. The words are ours.
@available(iOS 26, *)
private struct MainGlass: PrimitiveButtonStyle {
	let isBusy: Bool
	@Environment(\.look) private var look
	@Environment(\.isEnabled) private var isEnabled

	func makeBody(configuration: Configuration) -> some View {
		Button(action: configuration.trigger) {
			configuration.label
				.labelStyle(ButtonLabelStyle())
				.writing(.row.strong)
				.multilineTextAlignment(.center)
				.opacity(isBusy ? 0 : 1)
				.overlay { if isBusy { Spinner() } }
				.foregroundStyle(isEnabled || isBusy ? look.onMain : look.inkQuiet)
				.frame(maxWidth: .infinity, minHeight: 34)
		}
		.buttonStyle(.glassProminent)
		.buttonBorderShape(.capsule)
		.tint(look.main)
	}
}

extension ToolbarContent {
	/// Marks the button that a sheet grows out of.
	@ToolbarContentBuilder func grows(_ id: String, in space: Namespace.ID) -> some ToolbarContent {
		if #available(iOS 26, *) { matchedTransitionSource(id: id, in: space) } else { self }
	}
}

/// Room between two groups in a bar, so that each has a glass of its own.
struct BarGap: ToolbarContent {
	var body: some ToolbarContent {
		if #available(iOS 26, *) { ToolbarSpacer(.fixed, placement: .topBarTrailing) }
	}
}

extension SearchFieldPlacement {
	/// Always there. Before iOS 26 the field would hide behind the title until somebody pulls the page down.
	static var inSight: SearchFieldPlacement { if #available(iOS 26, *) { .automatic } else { .navigationBarDrawer(displayMode: .always) } }
}
