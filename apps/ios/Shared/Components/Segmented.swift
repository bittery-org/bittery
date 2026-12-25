import SwiftUI

/// Two to five possibilities that all fit beside each other. A choice counts at once.
struct Segmented<Value: Hashable>: View {
	let label: LocalizedStringResource
	let value: Value?
	let options: [(value: Value, label: LocalizedStringResource)]
	let onChange: (Value) -> Void
	@Environment(\.look) private var look
	@Environment(\.dynamicTypeSize) private var typeSize

	var body: some View {
		let rail = typeSize.isAccessibilitySize ? AnyLayout(VStackLayout(spacing: 2)) : AnyLayout(HStackLayout(spacing: 2))
		rail {
			ForEach(options, id: \.value) { option in
				let isChosen = option.value == value
				Button { onChange(option.value) } label: {
					Text(option.label).writing(isChosen ? .small.medium : .small).lineLimit(1).minimumScaleFactor(0.8)
						.foregroundStyle(isChosen ? look.ink : look.inkSoft)
						.padding(.horizontal, 10)
						.frame(maxWidth: .infinity, minHeight: 44)
						.background { if isChosen { Color.clear.surface(.capsule, look.key, look.shadowKey) } }
						.contentShape(.capsule)
				}
				.buttonStyle(PressedStyle())
				.accessibilityAddTraits(isChosen ? .isSelected : [])
			}
		}
		.padding(2)
		.surface(RoundedRectangle(cornerRadius: 24), look.well, look.shadowWell)
		.accessibilityElement(children: .contain)
		.accessibilityLabel(Text(label))
		.sensoryFeedback(.selection, trigger: value)
	}
}
