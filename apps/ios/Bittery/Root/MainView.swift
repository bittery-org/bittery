import SwiftUI

/// Everything behind the gate: the place that is open, and the bar below it.
struct MainView: View {
	let account: AccountStatus
	@Bindable var places: Places
	@Environment(\.look) private var look

	var body: some View {
		PlaceFrame(account: account) {
			switch places.main {
			case .items:
				Filters()
				ScrollView {
					LoadingRows().surface(.box, look.paper, look.shadowPaper).padding(.horizontal, 16).padding(.top, 36)
				}
				.scrollDisabled(true)
			case .security, .team: Color.clear
			}
		}
		.background { AppGround().ignoresSafeArea() }
		.safeAreaInset(edge: .bottom, spacing: 0) { Dock(place: $places.main) }
	}
}

private struct Dock: View {
	@Binding var place: MainPlace
	@Environment(\.look) private var look

	var body: some View {
		HStack(spacing: 10) {
			HStack(spacing: 0) {
				ForEach(MainPlace.allCases, id: \.self) { one in
					Button { place = one } label: { word(one) }
						.buttonStyle(PressedStyle())
						.accessibilityAddTraits(one == place ? .isSelected : [])
				}
			}
			.padding(4)
			.frame(minHeight: 60)
			.surface(.capsule, look.lift, look.shadowFloat)
			.accessibilityElement(children: .contain)
			.accessibilityLabel(Text(.navPlaces))
			Button {} label: {
				Sign(.lucidePlus, size: 24).frame(width: 60, height: 60).surface(.circle, look.lift, look.shadowFloat)
			}
			.buttonStyle(PressedStyle())
			.accessibilityLabel(Text(.itemNew))
		}
		.padding(.init(top: 36, leading: 16, bottom: 12, trailing: 16))
		.background {
			// The list runs out into the ground.
			LinearGradient(
				stops: [.init(color: look.page.opacity(0), location: 0), .init(color: look.page, location: 0.35)],
				startPoint: .top, endPoint: .bottom
			)
			.ignoresSafeArea(edges: .bottom)
			.allowsHitTesting(false)
		}
		.sensoryFeedback(.selection, trigger: place)
	}

	private func word(_ one: MainPlace) -> some View {
		VStack(spacing: 4) {
			Sign(one.sign, size: 24)
			// Three words share one line on every phone, so they grow only as far as they fit.
			Text(one.label).writing(.tiny.medium.with { $0.lineHeight = 1.2 }, upTo: .xLarge).lineLimit(1)
		}
		.foregroundStyle(one == place ? look.ink : look.inkQuiet)
		.frame(maxWidth: .infinity, minHeight: 52)
		.background(one == place ? look.quiet : .clear, in: .capsule)
		.contentShape(.capsule)
	}
}
