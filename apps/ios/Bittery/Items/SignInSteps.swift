import SwiftUI

/// The name of the switch at a hidden value.
func showLabel(_ label: String, _ isShown: Bool) -> LocalizedStringResource {
	isShown ? .vaultsDetailItemsDetailActionHideField(label: label) : .vaultsDetailItemsDetailActionShowField(label: label)
}

/// What a website asks for, in its order. The whole line copies, and the next step has the main button.
struct SignInSteps: View {
	let item: OpenedItem
	let model: OpenItemModel
	let shown: Set<String>
	@Environment(Copier.self) private var copier
	@Environment(\.look) private var look

	var body: some View {
		let steps = item.listed.steps
		if let only = steps.first, steps.count == 1, [.code, .note, .postalAddress].contains(only) {
			MainValue(item: item, step: only, model: model)
		} else if !steps.isEmpty {
			VStack(spacing: 0) {
				ForEach(Array(steps.enumerated()), id: \.element) { index, step in
					StepLine(item: item, step: step, model: model, isShown: shown.contains(step.rawValue), isNext: step == next)
						.overlay(alignment: .top) { if index > 0 { look.line.frame(height: 1).padding(.leading, 16) } }
				}
			}
			.surface(.inner, look.well, look.shadowWell)
		}
	}

	private var next: ItemStep? {
		if let next = copier.next, next.itemId == item.listed.itemId { return next.step }
		return item.listed.steps.first
	}
}

private struct StepLine: View {
	let item: OpenedItem
	let step: ItemStep
	let model: OpenItemModel
	let isShown: Bool
	let isNext: Bool
	@Environment(Copier.self) private var copier
	@Environment(\.look) private var look
	@Environment(\.dynamicTypeSize) private var typeSize

	var body: some View {
		let place = Copier.place(item.listed.itemId, step.rawValue)
		HStack(spacing: 14) {
			VStack(alignment: .leading, spacing: 0) {
			ValueLabel(text: String(localized: step.label), place: place)
				value
			}
			.frame(maxWidth: .infinity, alignment: .leading)
			.accessibilityElement(children: .combine)
			if step.isSecret, step != .code, step != .note { showButton }
			Button(action: copy) {
				CopySign(place: place)
					.foregroundStyle(isNext ? look.onMain : look.inkSoft)
					.frame(width: 44, height: 44)
					.surface(.circle, ground, isNext ? look.shadowMain : look.shadowKey)
			}
			.buttonStyle(PressedStyle())
			.accessibilityLabel(Text(.itemCopyStep(label: String(localized: step.label))))
		}
		.padding(.leading, 16)
		.padding(.trailing, 10)
		.frame(minHeight: 68)
		.contentShape(.rect)
		.onTapGesture(perform: copy)
		.overlay(alignment: .bottom) { CopyDrain(place: place) }
	}

	/// Very large words would leave no room for what they stand beside.
	private var showButton: some View {
		Button { model.toggle(step.rawValue) } label: {
			Group {
				if typeSize.isAccessibilitySize { Sign(isShown ? .lucideEyeOff : .lucideEye, size: 24) }
				else { Text(isShown ? .uiHide : .uiShow).writing(.row.medium).fixedSize() }
			}
			.frame(minWidth: 44, minHeight: 44)
			.contentShape(.rect)
		}
		.buttonStyle(PressedStyle())
		.accessibilityLabel(Text(showLabel(String(localized: step.label), isShown)))
	}

	private var ground: Ground {
		if !isNext { return Ground(look.key) }
		return look.isDark ? Ground(top: look.mainHover, bottom: look.main) : Ground(look.main)
	}

	private func copy() { Task { await copier.copy(step, of: item.listed) } }

	@ViewBuilder private var value: some View {
		let text = item.content.data.value(of: step) ?? ""
		switch step {
		case .code: OneTimeCode(model: model, item: item.content)
		case .number where !isShown: HiddenSecret(isBig: true, end: String(text.suffix(4)))
		case .number: ShownSecret(text: grouped(text), writing: .lead.with { ($0.isMono, $0.weight) = (true, 450) })
		case .cvv where !isShown: HiddenSecret(isBig: true, length: text.count)
		case .password where !isShown: HiddenSecret(isBig: true)
		case .password, .cvv: ShownSecret(text: text, writing: .lead.with { ($0.isMono, $0.weight) = (true, 450) })
		case .expiry: Text(verbatim: text.replacing("/", with: " / ")).writing(.value.medium)
		default: Text(verbatim: text).writing(.value.medium)
		}
	}

	private func grouped(_ number: String) -> String {
		stride(from: 0, to: number.count, by: 4).map { String(number.dropFirst($0).prefix(4)) }.joined(separator: " ")
	}
}

/// One thing alone in the well: a code, a note, an address.
private struct MainValue: View {
	let item: OpenedItem
	let step: ItemStep
	let model: OpenItemModel
	@Environment(Copier.self) private var copier
	@Environment(\.look) private var look
	@Environment(\.isSceneCaptured) private var isCaptured

	var body: some View {
		let place = Copier.place(item.listed.itemId, step.rawValue)
		VStack(alignment: .leading, spacing: 0) {
			ValueLabel(text: String(localized: step.label), place: place)
			if step == .code { OneTimeCode(model: model, item: item.content, writing: .hero) }
			else if step.isSecret, isCaptured { HiddenSecret() }
			else if step.isSecret { SelectableSecret(text: item.content.data.value(of: step) ?? "", writing: .value) }
			else { Text(verbatim: item.content.data.value(of: step) ?? "").writing(.value).textSelection(.enabled) }
			Button { Task { await copier.copy(step, of: item.listed) } } label: {
				HStack(spacing: 6) {
					CopySign(place: place, size: 16)
					Text(.itemCopy)
				}
			}
			.bitteryButton(.main, .wide)
			.padding(.top, 14)
			.accessibilityLabel(Text(.itemCopyStep(label: String(localized: step.label))))
		}
		.padding(16)
		.surface(.inner, look.well, look.shadowWell)
		.overlay(alignment: .bottom) { CopyDrain(place: place) }
		.clipShape(.inner)
	}
}

/// The code of this moment in two halves, and how long it is still good.
private struct OneTimeCode: View {
	/// From here on the colour says that the code will not last until it is typed.
	private static let late = 5
	let model: OpenItemModel
	let item: ItemProjection
	var writing: Writing = .big
	@Environment(\.look) private var look
	@Environment(\.isSceneCaptured) private var isCaptured

	var body: some View {
		let period = item.data.totpPeriod
		TimelineView(.periodic(from: .now, by: 1)) { time in
			let now = Int(time.date.timeIntervalSince1970)
			let left = period - now % period
			HStack(spacing: 14) {
				if model.isCodeBroken { Text(.itemCodeBroken).writing(.row).foregroundStyle(look.inkSoft) }
				else if isCaptured { HiddenSecret(isBig: true) }
				else {
					Text(verbatim: halves).writing(writing.tabular).speechSpellsOutCharacters()
					ring(left, of: period)
				}
			}
			.task(id: Turn(count: now / period, of: item.updatedAt)) { await model.readCode() }
		}
	}

	/// Another key makes other codes at once.
	private struct Turn: Hashable {
		let count: Int
		let of: String
	}

	private var halves: String {
		guard let code = model.code else { return " " }
		let half = (code.count + 1) / 2
		return "\(code.prefix(half)) \(code.dropFirst(half))"
	}

	private func ring(_ left: Int, of period: Int) -> some View {
		HStack(spacing: 6) {
			ZStack {
				Circle().stroke(look.lineStrong, lineWidth: 2)
				Circle().trim(from: 0, to: CGFloat(left) / CGFloat(period)).stroke(lineWidth: 2).rotationEffect(.degrees(-90))
					.animation(.linear(duration: 1), value: left)
			}
			.frame(width: 11, height: 11)
			Text(left <= Self.late ? .itemCodeNewIn(seconds: "\(left)") : .itemCodeLeft(seconds: "\(left)")).writing(.small.tabular)
		}
		.foregroundStyle(left <= Self.late ? look.symbol : look.inkQuiet)
		// In steps, because nobody wants to hear a countdown.
		.accessibilityElement(children: .ignore)
		.accessibilityLabel(Text(.itemCodeValid(seconds: "\(left <= Self.late ? Self.late : (left + 9) / 10 * 10)")))
	}
}

/// The line that runs empty while a copied secret is still there. It tells a time, so it also moves when
/// somebody wants no movement.
private struct CopyDrain: View {
	let place: String
	@Environment(Copier.self) private var copier
	@Environment(\.look) private var look

	var body: some View {
		if let last = copier.last, last.place == place, last.isSecret {
			TimelineView(.animation(minimumInterval: 0.1)) { time in
				let left = 1 - time.date.timeIntervalSince(last.at) / Clipboard.seconds
				if left > 0 { look.ink.frame(height: 2).scaleEffect(x: left, anchor: .leading) }
			}
			.accessibilityHidden(true)
		}
	}
}
