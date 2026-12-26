import SwiftUI

/// Every page before the app: a headline, one question, one button, and no box around them. It stands in a
/// `NavigationStack`, which has the bar with the name of the app.
struct OutsidePage<Behind: View, Content: View>: View {
	/// Which Server this is about, if somebody knows it already. Only its host, because the rest opens it.
	var serverHost: String?
	/// Lies below everything, like the list that sleeps.
	@ViewBuilder var behind: () -> Behind
	@ViewBuilder let content: () -> Content
	/// The field shows its edge and the words below it, too.
	@State private var hasKeyboard = false
	@Environment(\.look) private var look

	var body: some View {
		GeometryReader { page in
			ScrollView {
				// With large text the page is longer than the screen, and then its foot goes down with it.
				VStack(spacing: 0) {
					VStack(alignment: .leading, spacing: 0, content: content)
						.padding(.horizontal, 36)
						.padding(.vertical, 24)
						.frame(maxWidth: 472)
					Spacer(minLength: 0)
					if let serverHost {
						Text(verbatim: serverHost).writing(.tiny)
							.foregroundStyle(look.inkQuiet)
							.multilineTextAlignment(.center)
							.padding(.horizontal, 36)
							.padding(.vertical, 20)
					}
				}
				.frame(maxWidth: .infinity, minHeight: page.size.height)
			}
			.safeAreaPadding(.bottom, hasKeyboard ? 32 : 0)
			.scrollBounceBehavior(.basedOnSize)
			.scrollDismissesKeyboard(.interactively)
		}
		.onKeyboard { hasKeyboard = $0 }
		.navigationBarTitleDisplayMode(.inline)
		.toolbar { ToolbarItem(placement: .principal) { Wordmark() } }
		.background {
			// The whole screen, also behind the keyboard, so nothing in it moves when somebody writes.
			ZStack {
				OutsideGround()
				behind()
			}
			.ignoresSafeArea()
		}
	}
}

extension OutsidePage where Behind == EmptyView {
	init(serverHost: String? = nil, @ViewBuilder content: @escaping () -> Content) {
		self.init(serverHost: serverHost, behind: { EmptyView() }, content: content)
	}
}

struct PageHead: View {
	let title: LocalizedStringResource
	var text: LocalizedStringResource?
	var step: (Int, of: Int)?
	@Environment(\.look) private var look

	var body: some View {
		VStack(alignment: .leading, spacing: 0) {
			if let step { StepMarks(done: step.0, of: step.of).padding(.bottom, 20) }
			Text(title).writing(.hero).accessibilityAddTraits(.isHeader)
			if let text {
				Text(text).writing(.row.with { $0.lineHeight = 1.5 }).foregroundStyle(look.inkSoft).padding(.top, 10)
			}
		}
		.padding(.bottom, 28)
	}
}

/// What happened before this page, above its question.
struct WhatHappened: View {
	var title: LocalizedStringResource?
	let text: LocalizedStringResource
	@Environment(\.look) private var look

	var body: some View {
		VStack(alignment: .leading, spacing: 4) {
			if let title { Text(title).writing(.row.medium).accessibilityAddTraits(.isHeader) }
			Text(text).writing(.small).foregroundStyle(look.inkSoft)
		}
		.padding(16)
		.frame(maxWidth: .infinity, alignment: .leading)
		.surface(.inner, look.quiet)
		.padding(.bottom, 24)
	}
}

/// How far somebody is: one mark for each step.
private struct StepMarks: View {
	let done: Int
	let of: Int
	@Environment(\.look) private var look

	var body: some View {
		HStack(spacing: 5) {
			ForEach(0..<of, id: \.self) { step in
				Capsule().fill(step < done ? look.brand : look.lineStrong).frame(width: 22, height: 3)
			}
		}
		.accessibilityElement()
		.accessibilityLabel(Text(.outsideStep(step: "\(done)", of: "\(of)")))
	}
}

/// Something that concerns the whole app, in the place of the question.
struct MessagePage<Content: View>: View {
	let sign: ImageResource
	let title: LocalizedStringResource
	let text: LocalizedStringResource
	@ViewBuilder let content: () -> Content
	@Environment(\.look) private var look

	var body: some View {
		OutsidePage {
			Sign(sign, size: 21).foregroundStyle(look.inkSoft)
				.frame(width: 44, height: 44)
				.surface(.circle, look.key, look.shadowTile)
				.padding(.bottom, 16)
			PageHead(title: title, text: text)
			content()
		}
	}
}

/// The table while nobody knows yet what belongs on it. The ring only comes if it takes a while.
struct WaitingPage: View {
	@State private var takesLong = false

	var body: some View {
		OutsidePage {
			if takesLong {
				Spinner(size: 20).frame(maxWidth: .infinity).padding(.top, 180)
					.accessibilityElement()
					.accessibilityLabel(Text(.outsideWaiting))
			}
		}
		.task {
			try? await Task.sleep(for: .milliseconds(600))
			takesLong = !Task.isCancelled
		}
	}
}
