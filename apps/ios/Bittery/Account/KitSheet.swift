import SwiftUI
import UniformTypeIdentifiers

/// The Emergency Kit: whether somebody still has it, a new one, and a new Secret Key.
struct KitSheet: View {
	private enum Part { case overview, check, newKit, newSecretKey }

	let model: AccountModel
	let owner: String
	let hint: String?
	let isTravelling: Bool
	@State private var part = Part.overview
	@State private var isHeld = false
	@Environment(\.dismiss) private var dismiss
	@Environment(\.look) private var look

	var body: some View {
		AccountSheet(title: .kit, isHeld: isHeld) {
			switch part {
			case .overview: overview
			case .check: CheckKit(model: model, lead: .kitCheckLook, text: .kitCheckType, other: .kitNotFound, onOther: { part = .newKit }, onDone: { dismiss() })
			case .newKit: NewKit(model: model, owner: owner, isHeld: $isHeld) { dismiss() }
			case .newSecretKey:
				if isTravelling { JourneyFirst() } else { NewSecretKey(model: model, owner: owner, isHeld: $isHeld) { dismiss() } }
			}
		}
	}

	@ViewBuilder private var overview: some View {
		let isMissing = model.user?.hasRecoveryKey == false
		Paragraph(.kitWhat)
		VStack(alignment: .leading, spacing: 8) {
			point(.lucideLaptop, .kitWhenNewDevice)
			point(.lucideKeyRound, .kitWhenForgotten)
		}
		if isMissing {
			Button { part = .newKit } label: { Text(.kitCreate) }.bitteryButton(.main, .wide)
		} else {
			Paragraph(.kitNewEndsOld)
			Text(.kitStillThere).writing(.lead).accessibilityAddTraits(.isHeader)
			Button { part = .check } label: { Text(.kitYes) }.bitteryButton(.main, .wide)
			Button { part = .newKit } label: { Text(.kitNoMakeNew) }.bitteryButton(.normal, .wide)
		}
		VStack(alignment: .leading, spacing: 4) {
			if let hint { Text(.kitBeginsWith(hint: hint)).writing(.small).foregroundStyle(look.inkQuiet) }
			Text(.kitKeySeen).writing(.small).foregroundStyle(look.inkQuiet)
			Button { part = .newSecretKey } label: { Text(.kitMakeNewSecret) }.bitteryButton()
		}
		.padding(.top, 8)
	}

	private func point(_ sign: ImageResource, _ text: LocalizedStringResource) -> some View {
		HStack(alignment: .top, spacing: 10) {
			Sign(sign).foregroundStyle(look.inkQuiet)
			Text(text).writing(.row).foregroundStyle(look.inkSoft)
		}
	}
}

/// Whoever says that they have the sheet looks at it once.
struct CheckKit: View {
	let model: AccountModel
	let lead: LocalizedStringResource
	let text: LocalizedStringResource
	let other: LocalizedStringResource
	let onOther: () -> Void
	let onDone: () -> Void
	@State private var typed = ""
	@State private var problem: LocalizedStringResource?
	@State private var isBusy = false

	var body: some View {
		LastCharacters(lead: lead, text: text, typed: $typed, problem: $problem).onSubmit { Task { await check() } }
		Button { Task { await check() } } label: { Text(.kitCheck) }.bitteryButton(.main, .wide, busy: isBusy ? .kitCheckBusy : nil)
		Button(action: onOther) { Text(other) }.bitteryButton(.quiet, .wide).disabled(isBusy)
	}

	private func check() async {
		if isBusy { return }
		isBusy = true
		defer { isBusy = false }
		switch await model.checkKit(typed) {
		case .success(true):
			model.messages.say(.kitCheckDone)
			onDone()
		case .success(false): problem = .kitCheckWrong
		case .failure(let failure): problem = failure.code.text
		}
	}
}

private struct LastCharacters: View {
	static let count = RecoverModel.checkedLength
	let lead: LocalizedStringResource
	let text: LocalizedStringResource
	@Binding var typed: String
	@Binding var problem: LocalizedStringResource?

	var body: some View {
		Paragraph(text, lead: lead)
		LastCharactersField(typed: $typed, problem: problem).onChange(of: typed) { problem = nil }
	}
}

struct LastCharactersField: View {
	@Binding var typed: String
	let problem: LocalizedStringResource?

	var body: some View {
		Field(
			label: .kitCheckField,
			text: Binding { typed } set: { typed = String($0.uppercased().filter(PrintedKey.isSign).prefix(LastCharacters.count)) },
			error: problem, writing: .secret
		)
		.textInputAutocapitalization(.characters)
	}
}

/// Core makes the new key once the master password is right.
private struct PasswordForSheet: View {
	let model: AccountModel
	let kind: AccountKeyKind
	let onReady: (NewSheet) -> Void
	@State private var masterPassword = ""
	@State private var problem: LocalizedStringResource?
	@State private var isBusy = false

	var body: some View {
		Field(label: .masterPassword, text: $masterPassword, error: problem, isSecret: true).onChange(of: masterPassword) { problem = nil }
			.onSubmit { Task { await prepare() } }
		Button { Task { await prepare() } } label: { Text(kind == .recoveryKey ? .kitNewAction : .outsideContinue) }
			.bitteryButton(.main, .wide, busy: isBusy ? .kitNewBusy : nil)
	}

	private func prepare() async {
		if isBusy { return }
		if masterPassword.isEmpty { return problem = .masterPasswordMissing }
		isBusy = true
		defer { isBusy = false }
		switch await model.prepareSheet(kind, with: masterPassword) {
		case .success(let sheet): onReady(sheet)
		case .failure(let failure): problem = failure.code == .credentialsRejected ? .errorMasterPasswordWrong : failure.code.text
		}
	}
}

/// A new sheet with a new Recovery Key. The Secret Key stays, and so does every other device. First the file, then the
/// change: so nobody is left with a key that they do not have.
struct NewKit: View {
	let model: AccountModel
	let owner: String
	@State private var sheet: NewSheet?
	/// They have looked at the Secret Key on a sheet a moment ago.
	private let lastCharacters: String?
	@Binding private var isHeld: Bool
	private let onDone: () -> Void
	@State private var isSaved = false
	@State private var counts = false
	@State private var isBusy = false
	@State private var isUnknown = false
	@State private var problem: LocalizedStringResource?

	init(
		model: AccountModel, owner: String, sheet: NewSheet? = nil, lastCharacters: String? = nil, isHeld: Binding<Bool> = .constant(true),
		onDone: @escaping () -> Void
	) {
		(self.model, self.owner, self.lastCharacters, self.onDone) = (model, owner, lastCharacters, onDone)
		(_sheet, _isHeld) = (State(initialValue: sheet), isHeld)
	}

	var body: some View {
		if counts {
			CheckKit(model: model, lead: .kitCheckTitle, text: .kitCheckType, other: .later, onOther: onDone, onDone: onDone)
		} else if let sheet {
			if isUnknown {
				NoAnswer(text: .kitUnknownText, isBusy: isBusy) { Task { await makeItCount(sheet) } }
			} else {
				Paragraph(.kitShownOnce, lead: "\(String(localized: .kitTitleNew)).")
				KitKeys(kit: sheet.kit)
				if let problem { Problem("\(String(localized: .kitDoesNotCount)) \(String(localized: problem))") }
				SaveKitButton(model: model, kit: sheet.kit, owner: owner, isSaved: isSaved, isBusy: isBusy) {
					isSaved = true
					Task { await makeItCount(sheet) }
				}
			}
		} else {
			Paragraph(.kitNewText, lead: .kitNew)
			PasswordForSheet(model: model, kind: .recoveryKey) { (sheet, isHeld) = ($0, true) }
		}
	}

	private func makeItCount(_ sheet: NewSheet) async {
		if isBusy { return }
		(isBusy, problem) = (true, nil)
		defer { isBusy = false }
		switch await model.change(.recoveryKey, with: sheet.masterPassword, refused: .kitNotChanged) {
		case .changed:
			(isUnknown, isHeld) = (false, false)
			guard let lastCharacters else { return counts = true }
			// Nobody has to type the same characters twice.
			_ = await model.checkKit(lastCharacters)
			model.messages.say(.secretKeyDone)
			onDone()
		case .unknown: isUnknown = true
		case .refused(let text): (isUnknown, problem) = (false, text)
		case .locked, .wrongPassword: (isUnknown, problem) = (false, .kitNotChanged)
		}
	}
}

/// The change may have arrived. Sending it again finds out, and does no harm if it has.
private struct NoAnswer: View {
	let text: LocalizedStringResource
	let isBusy: Bool
	let onAsk: () -> Void

	var body: some View {
		Text(.kitUnknownTitle).writing(.lead).accessibilityAddTraits(.isHeader)
		Paragraph(text)
		Button(action: onAsk) { Text(.kitUnknownAsk) }.bitteryButton(.main, .wide, busy: isBusy ? .kitUnknownBusy : nil)
	}
}

/// The keys, the only time they are shown.
struct KitKeys: View {
	let kit: EmergencyKit
	@Environment(\.look) private var look
	@Environment(\.isSceneCaptured) private var isCaptured

	var body: some View {
		VStack(alignment: .leading, spacing: 16) {
			if let key = kit.secretKey { part(.kitSecretKey, key, .kitSecretKeyWhy) }
			if let key = kit.recoveryKey { part(.kitRecoveryKey, key, .kitRecoveryKeyWhy) }
		}
		.padding(16)
		.frame(maxWidth: .infinity, alignment: .leading)
		.surface(.inner, look.well, look.shadowWell)
	}

	private func part(_ name: LocalizedStringResource, _ key: String, _ use: LocalizedStringResource) -> some View {
		VStack(alignment: .leading, spacing: 4) {
			Text(name).writing(.small.medium)
			if isCaptured { HiddenSecret() } else {
				Text(verbatim: key.replacing("-", with: "-\u{200B}")).writing(.secret.medium).privacySensitive().speechSpellsOutCharacters()
			}
			Text(use).writing(.small).foregroundStyle(look.inkSoft)
		}
	}
}

struct SaveKitButton: View {
	let model: AccountModel
	let kit: EmergencyKit
	let owner: String
	let isSaved: Bool
	let isBusy: Bool
	/// Only once the file lies where somebody has chosen, or again for what comes after it.
	let onSaved: () -> Void
	@State private var isSaving = false

	var body: some View {
		Button { if isSaved { onSaved() } else { isSaving = true } } label: { Text(isSaved ? .tryAgain : .kitDownload) }
			.bitteryButton(.main, .wide, busy: isBusy ? .kitDownloadBusy : nil)
			.savesKit(isPresented: $isSaving, kit: kit, owner: owner, core: model.core, onSaved: onSaved)
	}
}

extension View {
	func savesKit(isPresented: Binding<Bool>, kit: EmergencyKit?, owner: String, core: any CoreClient, onSaved: @escaping () -> Void) -> some View {
		modifier(SavesKit(isPresented: isPresented, kit: kit, owner: owner, core: core, onSaved: onSaved))
	}
}

/// Asks where the sheet goes. Until somebody has said it, the file lies where opened files do, and it goes from there
/// whatever they answer. A `fileExporter` would leave its own copy in the temporary folder.
private struct SavesKit: ViewModifier {
	@Binding var isPresented: Bool
	let kit: EmergencyKit?
	let owner: String
	let core: any CoreClient
	let onSaved: () -> Void
	@State private var file: URL?
	@State private var hasFailed = false

	func body(content: Content) -> some View {
		content
			.task(id: isPresented) {
				guard isPresented, let kit else { return }
				// The line that Bittery reads back from the code on the sheet and from the file.
				let code: String? = if case .succeeded(.emergencyKitWritten(let text)) = await core.request(.writeEmergencyKit(kit: kit)) { text } else { nil }
				let paper = KitPaper(kit: kit, name: owner, code: code)
				file = OpenedFiles.put(paper.data, named: "\(String(localized: .kitFileName)).pdf")
				(hasFailed, isPresented) = (file == nil, false)
			}
			.fileMover(isPresented: Binding { file != nil } set: { if !$0 { drop() } }, file: file) { result in
				drop()
				if case .success = result { onSaved() } else { hasFailed = true }
			}
			.alert(Text(.errorFileNotSaved), isPresented: $hasFailed) {}
			.onDisappear(perform: drop)
	}

	private func drop() {
		if file == nil { return }
		file = nil
		OpenedFiles.empty()
	}
}

/// A new Secret Key signs every other device out. The old one counts until the person has the new sheet, so nobody locks
/// themselves out. It ends the Recovery Key too, so a whole new kit follows at once.
private struct NewSecretKey: View {
	let model: AccountModel
	let owner: String
	@Binding var isHeld: Bool
	let onDone: () -> Void
	@State private var sheet: NewSheet?
	@State private var isSaved = false
	@State private var typed = ""
	@State private var problem: LocalizedStringResource?
	@State private var isBusy = false
	@State private var isUnknown = false
	@State private var following: (sheet: NewSheet?, lastCharacters: String)?
	@Environment(\.look) private var look

	var body: some View {
		if let following {
			NewKit(model: model, owner: owner, sheet: following.sheet, lastCharacters: following.lastCharacters, isHeld: $isHeld, onDone: onDone)
		} else if let sheet {
			if isUnknown {
				NoAnswer(text: .secretKeyUnknownText, isBusy: isBusy) { Task { await makeItCount(sheet) } }
			} else if isSaved {
				LastCharacters(lead: .secretKeyCheck, text: .secretKeyCheckText, typed: $typed, problem: $problem)
				Button { Task { await makeItCount(sheet) } } label: { Text(.secretKeySwitch) }.bitteryButton(.main, .wide, busy: isBusy ? .secretKeySwitchBusy : nil)
				Button { isSaved = false } label: { Text(.uiBack) }.bitteryButton(.quiet, .wide).disabled(isBusy)
			} else {
				Paragraph(.secretKeySaveFirstText, lead: .secretKeySaveFirst)
				KitKeys(kit: sheet.kit)
				SaveKitButton(model: model, kit: sheet.kit, owner: owner, isSaved: false, isBusy: false) { isSaved = true }
			}
		} else {
			consequences
			PasswordForSheet(model: model, kind: .secretKey) { (sheet, isHeld) = ($0, true) }
		}
	}

	@ViewBuilder private var consequences: some View {
		let others = (model.devices ?? []).filter { !$0.isCurrentSession }
		Paragraph(.secretKeyNewText, lead: .secretKeyNew)
		if !others.isEmpty {
			let names = peopleWord(others.map(\.name).uniqued(), shown: 4)
			point(.lucideLaptop, others.count == 1 ? .secretKeyDevicesOne(devices: names) : .secretKeyDevices(devices: names), .secretKeyDevicesText)
		}
		point(.lucideFileText, .secretKeyOldKit, .secretKeyOldKitText)
		point(.lucideCircleCheck, .secretKeyStays, .secretKeyStaysText)
	}

	private func point(_ sign: ImageResource, _ title: LocalizedStringResource, _ text: LocalizedStringResource) -> some View {
		HStack(alignment: .top, spacing: 12) {
			Sign(sign).foregroundStyle(look.inkQuiet).padding(.top, 2)
			VStack(alignment: .leading, spacing: 0) {
				Text(title).writing(.row.medium)
				Text(text).writing(.small).foregroundStyle(look.inkSoft)
			}
		}
	}

	private func makeItCount(_ sheet: NewSheet) async {
		if isBusy { return }
		guard typed.count == LastCharacters.count, sheet.kit.secretKey?.hasSuffix(typed) == true else { return problem = .secretKeyCheckWrong }
		isBusy = true
		defer { isBusy = false }
		switch await model.change(.secretKey, with: sheet.masterPassword, refused: .secretKeyRefused) {
		case .unknown: isUnknown = true
		case .refused(let text): (isUnknown, problem) = (false, text)
		case .wrongPassword: (isUnknown, problem) = (false, .errorMasterPasswordWrong)
		case .locked: break
		case .changed:
			// Without the new sheet its page asks for the master password once more.
			let next = try? await model.prepareSheet(.recoveryKey, with: sheet.masterPassword).get()
			following = (next, typed)
		}
	}
}
