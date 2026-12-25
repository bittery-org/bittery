import SwiftUI

/// Asks Core for a password, and keeps how the last one of each kind was made.
@MainActor @Observable
final class PasswordMaker {
	private(set) var made: NewPassword?
	private(set) var characters = Characters()
	private(set) var words = 4
	private(set) var isOfWords = false
	/// Whoever drags the slider asks faster than Core answers. Only the last answer counts.
	private var asked = 0

	struct Characters: Hashable { var length = 16, digits = true, symbols = true }

	private var recipe: PasswordRecipe {
		isOfWords
			? .words(count: words, language: Bundle.main.preferredLocalizations.first?.hasPrefix("de") == true ? .de : .en)
			: .characters(digits: characters.digits, length: characters.length, symbols: characters.symbols)
	}

	func make(with core: any CoreClient) async -> String? {
		asked += 1
		let mine = asked
		guard case .succeeded(.passwordMade(let made)) = await core.request(.makePassword(recipe: recipe)), mine == asked else { return nil }
		self.made = made
		return made.password
	}

	func change(isOfWords: Bool? = nil, words: Int? = nil, characters: Characters? = nil) {
		if let isOfWords { self.isOfWords = isOfWords }
		if let words { self.words = words }
		if let characters { self.characters = characters }
	}

	func forget() { (asked, made) = (asked + 1, nil) }
}

/// A password: written, pasted or made. How the next one is made opens below its field.
struct PasswordLine: View {
	let model: EntryModel
	@State private var maker = PasswordMaker()
	@State private var isAdjusting = false
	@State private var lately: [MadePassword] = []
	@Environment(Copier.self) private var copier
	/// How easily somebody guesses what was typed.
	@State private var rating: NewPasswordStrength?
	@Environment(\.look) private var look

	var body: some View {
		VStack(alignment: .leading, spacing: 4) {
			EntryLine(label: .itemStepPassword) {
				HStack(spacing: 0) {
					WritingField(
						text: Binding { model.draft[.password] } set: { own($0) }, label: .itemStepPassword,
						placeholder: model.isNew ? .formPasswordAsk : nil, isSecret: !model.isNew && maker.made == nil, isMono: true)
					if maker.made != nil {
						Button { make() } label: {
							Sign(.lucideRefreshCw).foregroundStyle(look.inkSoft).frame(width: 44, height: 32).contentShape(.rect)
						}
						.buttonStyle(PressedStyle())
						.accessibilityLabel(Text(.formPasswordAnother))
						Button { takeAlong() } label: {
							CopySign(place: Copier.place("form", "password")).foregroundStyle(look.inkSoft).frame(width: 44, height: 32).contentShape(.rect)
						}
						.buttonStyle(PressedStyle())
						.accessibilityLabel(Text(.itemCopyStep(label: String(localized: .itemStepPassword))))
					}
				}
			}
			HStack(spacing: 16) {
				if let made = maker.made {
					Quality(strength: made.strength, isOfWords: maker.isOfWords)
					QuietLink(.formPasswordAdjust) { withAnimation(Sizes.easeMove(Sizes.durationSlow)) { isAdjusting.toggle() } }
					QuietLink(.formPasswordOwn) { own("") }
				} else {
					if let rating { Quality(strength: rating, isOfWords: false) }
					QuietLink(!model.isNew ? .formPasswordGenerate : model.draft[.password].isEmpty ? .formPasswordMake : .formPasswordRatherMake) { make() }
				}
			}
			.padding(.horizontal, 16)
			if isAdjusting, maker.made != nil {
				RecipeFields(maker: maker, onChange: make)
				if !lately.isEmpty { MadeLately(passwords: lately, onUse: use) }
			}
		}
		.task(id: isAdjusting) { if isAdjusting { lately = await model.madeLately() } }
		.task(id: model.draft[.password]) { rating = maker.made == nil ? await model.rating() : nil }
	}

	/// The fields for the recipe need the room of the keyboard.
	private func make() {
		UIApplication.shared.sendAction(#selector(UIResponder.resignFirstResponder), to: nil, from: nil, for: nil)
		Task { if let password = await maker.make(with: model.core) { model.use(made: password) } }
	}

	private func use(_ password: String) {
		maker.forget()
		isAdjusting = false
		model.use(made: password)
	}

	/// Whoever takes it to the website finds it again, also if Bittery is locked before they save.
	private func takeAlong() {
		copier.copySecret(model.draft[.password], of: "form", named: "password")
		Task { await model.noteMade(isTakenAlong: true) }
	}

	private func own(_ text: String) {
		if text == model.draft[.password] { return }
		maker.forget()
		isAdjusting = false
		model.write(.password, text)
	}
}

/// Whoever was locked out before they saved finds the password here again.
private struct MadeLately: View {
	let passwords: [MadePassword]
	let onUse: (String) -> Void
	@Environment(\.look) private var look
	@Environment(\.isSceneCaptured) private var isCaptured

	var body: some View {
		VStack(alignment: .leading, spacing: 0) {
			Text(.formPasswordEarlier).writing(.small.medium).foregroundStyle(look.inkSoft).accessibilityAddTraits(.isHeader)
				.padding(.bottom, 4)
			ForEach(Array(passwords.enumerated()), id: \.offset) { _, made in
				Button { onUse(made.password) } label: {
					VStack(alignment: .leading, spacing: 0) {
						if isCaptured { HiddenSecret().frame(minHeight: 22) } else { ShownSecret(text: made.password).lineLimit(1) }
						Text(verbatim: [made.website, ago(made.usedAt)].compactMap(\.self).joined(separator: ", "))
							.writing(.small).foregroundStyle(look.inkQuiet).lineLimit(1)
					}
					.frame(maxWidth: .infinity, minHeight: 52, alignment: .leading)
					.contentShape(.rect)
				}
				.buttonStyle(PressedStyle())
				.accessibilityHint(Text(.passwordMadeUse))
			}
		}
		.padding(16)
		.surface(.inner, look.quiet)
	}
}

private struct Quality: View {
	let strength: NewPasswordStrength
	let isOfWords: Bool
	@Environment(\.look) private var look

	var body: some View {
		HStack(spacing: 6) {
			if strength == .strong { Sign(.lucideCheck, size: 14) }
			Text(word).writing(.small)
		}
		.foregroundStyle(strength == .strong ? look.good : strength == .weak ? look.dangerInk : look.inkQuiet)
	}

	private var word: LocalizedStringResource {
		switch strength {
		case .strong: .formPasswordStrong
		case .fair: isOfWords ? .formPasswordFairWords : .formPasswordFair
		case .weak: .formPasswordWeak
		}
	}
}

/// How the next password is made. Every change makes one at once.
private struct RecipeFields: View {
	let maker: PasswordMaker
	let onChange: () -> Void
	@Environment(\.look) private var look

	var body: some View {
		VStack(alignment: .leading, spacing: 12) {
			Segmented(
				label: .formPasswordKind, value: maker.isOfWords, options: [(false, .formPasswordCharacters), (true, .formPasswordWords)]
			) { change(isOfWords: $0) }
			let size = maker.isOfWords ? maker.words : maker.characters.length
			HStack(spacing: 12) {
				Slider(
					value: Binding { Double(size) } set: { resize(Int($0.rounded())) }, in: maker.isOfWords ? 3...8 : 8...40, step: 1
				) { Text(.formPasswordLength) }
				.accessibilityValue(Text(sizeWord(size)))
				Text(sizeWord(size)).writing(.small.tabular).frame(minWidth: 80, alignment: .trailing)
			}
			if maker.isOfWords {
				Text(.formPasswordWordsWhy).writing(.small).foregroundStyle(look.inkQuiet)
			} else {
				Toggle(isOn: Binding { maker.characters.digits } set: { on in change { $0.digits = on } }) { Text(.formPasswordNumbers).writing(.row) }
				Toggle(isOn: Binding { maker.characters.symbols } set: { on in change { $0.symbols = on } }) { Text(.formPasswordSymbols).writing(.row) }
			}
		}
		.tint(look.main)
		.padding(16)
		.surface(.inner, look.quiet)
	}

	private func sizeWord(_ size: Int) -> LocalizedStringResource {
		maker.isOfWords ? .formPasswordWordsOf(count: "\(size)") : .formPasswordLengthOf(count: "\(size)")
	}

	private func change(isOfWords: Bool) {
		maker.change(isOfWords: isOfWords)
		onChange()
	}

	private func resize(_ size: Int) {
		if size == (maker.isOfWords ? maker.words : maker.characters.length) { return }
		if maker.isOfWords { maker.change(words: size) } else { return change { $0.length = size } }
		onChange()
	}

	private func change(_ change: (inout PasswordMaker.Characters) -> Void) {
		var characters = maker.characters
		change(&characters)
		maker.change(characters: characters)
		onChange()
	}
}
