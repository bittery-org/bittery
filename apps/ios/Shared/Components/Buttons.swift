import SwiftUI

/// `main` stands at most once in a view: what most people want to do here. `danger` is only the button that
/// confirms in a question, and `quietDanger` leads there.
enum ButtonKind { case main, normal, quiet, danger, quietDanger }

enum ButtonSize {
	case normal, big, wide

	var height: CGFloat {
		switch self {
		case .normal: Sizes.spacingTap
		case .big: 44
		case .wide: 48
		}
	}
}

/// The look of every button. `busy` says what is going on, and a ring takes the place of the words meanwhile.
struct BitteryButtonStyle: ButtonStyle {
	var kind: ButtonKind = .normal
	var size: ButtonSize = .normal
	var busy: LocalizedStringResource?
	@Environment(\.look) private var look
	@Environment(\.isEnabled) private var isEnabled

	func makeBody(configuration: Configuration) -> some View {
		configuration.label
			.labelStyle(ButtonLabelStyle())
			.writing(writing)
			.multilineTextAlignment(.center)
			.opacity(busy == nil ? 1 : 0)
			.overlay { if busy != nil { Spinner() } }
			.foregroundStyle(ink)
			.padding(.horizontal, size == .normal ? 12 : 14)
			.padding(.vertical, 4)
			.frame(maxWidth: size == .wide ? .infinity : nil, minHeight: size.height)
			.background { if let ground { Color.clear.surface(.capsule, ground, layers) } }
			.brightness(configuration.isPressed && ground != nil ? (look.isDark ? 0.03 : -0.03) : 0)
			.scaleEffect(configuration.isPressed ? 0.975 : 1)
			.animation(.easeOut(duration: Sizes.durationFast), value: configuration.isPressed)
			.opacity(isEnabled || busy != nil || kind == .main ? 1 : 0.45)
			.frame(minHeight: 44)
			.contentShape(.rect)
	}

	private var isReady: Bool { isEnabled || busy != nil }

	private var writing: Writing {
		let writing: Writing = size == .wide ? .row : .small
		return switch kind {
		case .main: writing.strong
		case .quiet: writing.quiet
		case .normal, .danger, .quietDanger: writing.medium
		}
	}

	private var ink: Color {
		switch kind {
		// Grey instead of a pale violet: it is not there yet.
		case .main: isReady ? look.onMain : look.inkQuiet
		case .normal: look.ink
		case .quiet: look.inkSoft
		case .danger: look.onMain
		case .quietDanger: look.dangerInk
		}
	}

	private var ground: Ground? {
		switch kind {
		case .main where !isReady: Ground(look.key)
		case .main: look.isDark ? Ground(top: look.mainHover, bottom: look.main) : Ground(look.main)
		case .normal: Ground(look.key)
		case .danger: Ground(look.danger)
		case .quiet, .quietDanger: nil
		}
	}

	private var layers: [Layer] {
		switch kind {
		case .main: isReady ? look.shadowMain : look.shadowKey
		case .normal: look.shadowKey
		case .quiet, .danger, .quietDanger: []
		}
	}
}

struct ButtonLabelStyle: LabelStyle {
	func makeBody(configuration: Configuration) -> some View {
		HStack(spacing: 6) {
			configuration.icon
			configuration.title
		}
	}
}

extension View {
	func bitteryButton(
		_ kind: ButtonKind = .normal, _ size: ButtonSize = .normal, busy: LocalizedStringResource? = nil
	) -> some View {
		buttonStyle(BitteryButtonStyle(kind: kind, size: size, busy: busy))
			.allowsHitTesting(busy == nil)
			.accessibilityLabel(busy.map { Text($0) } ?? Text(verbatim: ""), isEnabled: busy != nil)
	}
}

extension View {
	/// Takes as much room as it shows, and still a finger finds it on 44 points.
	func touchable(_ shown: CGFloat) -> some View {
		frame(minHeight: 44).contentShape(.rect).padding(.vertical, (shown - 44) / 2)
	}
}

/// Something else that can be done here, in quiet words. It is higher to the finger than it looks.
struct QuietLink: View {
	let text: LocalizedStringResource
	let action: () -> Void
	@Environment(\.look) private var look

	init(_ text: LocalizedStringResource, action: @escaping () -> Void) {
		(self.text, self.action) = (text, action)
	}

	var body: some View {
		Button(action: action) {
			Text(text).writing(.small.quiet).foregroundStyle(look.inkQuiet)
				.padding(.horizontal, 8)
				.frame(minHeight: 44)
				.contentShape(.rect)
		}
		.buttonStyle(PressedStyle())
		// The words stand in line with everything else, and only the finger has more room.
		.padding(.horizontal, -8)
	}
}

/// What answers to a finger by stepping back a little.
struct PressedStyle: ButtonStyle {
	func makeBody(configuration: Configuration) -> some View {
		configuration.label.opacity(configuration.isPressed ? 0.6 : 1)
			.animation(.easeOut(duration: Sizes.durationFast), value: configuration.isPressed)
	}
}

/// Whoever shows it says in words what is going on.
struct Spinner: View {
	var size: CGFloat = 16
	@State private var turns = false

	var body: some View {
		ZStack {
			Circle().inset(by: 1).stroke(lineWidth: 2).opacity(0.3)
			Circle().inset(by: 1).trim(from: 0, to: 0.25).stroke(lineWidth: 2)
				.rotationEffect(.degrees(turns ? 225 : -135))
				.animation(.linear(duration: 0.65).repeatForever(autoreverses: false), value: turns)
		}
		.frame(width: size, height: size)
		.accessibilityHidden(true)
		.onAppear { turns = true }
	}
}
