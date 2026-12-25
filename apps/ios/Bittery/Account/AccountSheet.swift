import SwiftUI

/// The frame of everything that somebody changes about their Account.
struct AccountSheet<Content: View>: View {
	let title: LocalizedStringResource
	/// Nothing may be left half done.
	var isBusy = false
	/// A key stands here only once, so no slip of the finger takes it away.
	var isHeld = false
	@ViewBuilder let content: () -> Content
	@Environment(\.dismiss) private var dismiss
	@Environment(\.look) private var look

	var body: some View {
		NavigationStack {
			ScrollView {
				VStack(alignment: .leading, spacing: 16, content: content)
					.padding(.horizontal, 20)
					.padding(.vertical, 16)
					.frame(maxWidth: .infinity, alignment: .leading)
			}
			.scrollDismissesKeyboard(.interactively)
			.background { look.sheet.ignoresSafeArea() }
			.navigationTitle(Text(title))
			.navigationBarTitleDisplayMode(.inline)
			.toolbar {
				ToolbarItem(placement: .cancellationAction) {
					Button { dismiss() } label: { Image(.lucideX) }.accessibilityLabel(Text(.uiClose)).disabled(isBusy)
				}
			}
		}
		.presentationDetents([.large])
		.presentationBackground { look.sheet }
		.interactiveDismissDisabled(isBusy || isHeld)
		.showingMessages()
		.bitteryLook()
	}
}

struct Paragraph: View {
	let text: LocalizedStringResource
	/// The first words, a little stronger.
	var lead: LocalizedStringResource?
	@Environment(\.look) private var look

	init(_ text: LocalizedStringResource, lead: LocalizedStringResource? = nil) { (self.text, self.lead) = (text, lead) }

	var body: some View {
		(lead.map { Text($0).fontWeight(.medium).foregroundStyle(look.ink) + Text(verbatim: " ") + Text(text) } ?? Text(text))
			.writing(.row).foregroundStyle(look.inkSoft)
	}
}

/// All Vaults have to be there for it.
struct JourneyFirst: View {
	var body: some View { Paragraph(.travelFirst) }
}

struct PasswordSheet: View {
	private static let shortest = 8
	let model: AccountModel
	let owner: String
	let isTravelling: Bool
	@State private var current = ""
	@State private var next = ""
	@State private var again = ""
	@State private var problem: (field: Int, text: LocalizedStringResource)?
	@State private var isBusy = false
	@State private var sheet: NewSheet?
	@Environment(\.dismiss) private var dismiss

	var body: some View {
		if let sheet {
			AccountSheet(title: .kitTitleNew, isHeld: true) { NewKit(model: model, owner: owner, sheet: sheet) { dismiss() } }
		} else {
			AccountSheet(title: .masterPassword, isBusy: isBusy) {
				if isTravelling { JourneyFirst() } else {
					field(0, .passwordCurrent, $current)
					field(1, .passwordNew, $next, hint: .passwordNewHint)
					field(2, .passwordAgain, $again).onSubmit { Task { await save() } }
					Paragraph(.settingKitEnds)
					Button { Task { await save() } } label: { Text(.passwordChange) }.bitteryButton(.main, .wide, busy: isBusy ? .passwordBusy : nil)
				}
			}
		}
	}

	private func field(_ index: Int, _ label: LocalizedStringResource, _ text: Binding<String>, hint: LocalizedStringResource? = nil) -> some View {
		Field(label: label, text: text, hint: hint, error: problem?.field == index ? problem?.text : nil, isSecret: true)
			.onChange(of: text.wrappedValue) { problem = nil }
	}

	private func save() async {
		if isBusy { return }
		if current.isEmpty { return problem = (0, .passwordCurrentMissing) }
		if next.count < Self.shortest { return problem = (1, .passwordNewTooShort) }
		if next != again { return problem = (2, .passwordNotTheSame) }
		isBusy = true
		defer { isBusy = false }
		switch await model.change(.masterPassword(newMasterPassword: next), with: current, refused: .passwordRefused) {
		case .wrongPassword: problem = (0, .errorMasterPasswordWrong)
		case .refused(let text): problem = (1, text)
		case .unknown: problem = (1, .passwordUnknown)
		case .locked: break
		case .changed:
			model.messages.say(.passwordChanged)
			if case .success(let sheet) = await model.prepareSheet(.recoveryKey, with: next) { return self.sheet = sheet }
			model.messages.say(.kitIsDue)
			dismiss()
		}
	}
}

/// The name and the address of the person.
struct PersonSheet: View {
	let model: AccountModel
	let owner: String
	let email: String
	let isTravelling: Bool
	@State private var newName: String
	@State private var newEmail: String
	@State private var masterPassword = ""
	@State private var code = ""
	/// It is on its way to the new address.
	@State private var isCodeSent = false
	@State private var isAsking = false
	@State private var problem: (field: Int, text: LocalizedStringResource)?
	@State private var isBusy = false
	@State private var sheet: NewSheet?
	@Environment(\.dismiss) private var dismiss

	init(model: AccountModel, owner: String, email: String, isTravelling: Bool) {
		(self.model, self.owner, self.email, self.isTravelling) = (model, owner, email, isTravelling)
		(_newName, _newEmail) = (State(initialValue: owner), State(initialValue: email))
	}

	private var address: String { newEmail.trimmingCharacters(in: .whitespaces).lowercased() }
	private var isNewEmail: Bool { address != email.lowercased() }

	var body: some View {
		if let sheet {
			AccountSheet(title: .kitTitleNew, isHeld: true) { NewKit(model: model, owner: owner, sheet: sheet) { dismiss() } }
		} else {
			AccountSheet(title: isCodeSent ? .recoverCodeTitle : .settingEdit, isBusy: isBusy) { if isCodeSent { codeForm } else { form } }
				.question(isPresented: $isAsking) {
					Question(
						title: .emailQuestion(email: address), text: .emailQuestionText, confirm: .emailChange, cancel: .cancel, busy: isBusy ? .saving : nil,
						onConfirm: { Task { await changeEmail(nil) } }
					) {}
				}
		}
	}

	@ViewBuilder private var form: some View {
		Field(label: .signUpName, text: $newName, error: said(0)).textContentType(.name)
		Field(label: .signInEmail, text: $newEmail, hint: isTravelling ? .travelFirstEmail : .signUpEmailHint, error: said(1))
			.keyboardType(.emailAddress).textInputAutocapitalization(.never).disabled(isTravelling)
		if isNewEmail {
			Field(label: .masterPassword, text: $masterPassword, error: said(2), isSecret: true).onSubmit { Task { await save() } }
			Paragraph(.settingKitEnds)
		}
		Button { Task { await save() } } label: { Text(.save) }.bitteryButton(.main, .wide, busy: isBusy ? .saving : nil)
			.onChange(of: [newName, newEmail, masterPassword]) { problem = nil }
	}

	@ViewBuilder private var codeForm: some View {
		Paragraph(.recoverCodeText(email: address))
		Field(label: .emailCode, text: $code, error: said(3)).keyboardType(.numberPad).textContentType(.oneTimeCode)
			.onChange(of: code) { problem = nil }
		Button { Task { await changeEmail(code) } } label: { Text(.emailChange) }.bitteryButton(.main, .wide, busy: isBusy ? .saving : nil)
			.disabled(code.count != 6)
		Button { (isCodeSent, code, problem) = (false, "", nil) } label: { Text(.uiBack) }.bitteryButton(.quiet, .wide).disabled(isBusy)
	}

	private func said(_ field: Int) -> LocalizedStringResource? { problem?.field == field ? problem?.text : nil }

	private func save() async {
		if isBusy { return }
		let written = newName.trimmingCharacters(in: .whitespaces)
		if written.isEmpty { return problem = (0, .signUpNameTitle) }
		if isNewEmail, !isEmail(address) { return problem = (1, .signInEmailInvalid) }
		if isNewEmail, masterPassword.isEmpty { return problem = (2, .masterPasswordMissing) }
		isBusy = true
		defer { isBusy = false }
		if written != owner, case .failed(let error) = await model.core.request(.changeName(accountId: model.accountId, name: written)) {
			return problem = (0, error.code.text)
		}
		if !isNewEmail {
			model.messages.say(.saved)
			return dismiss()
		}
		switch await model.core.request(.prepareEmailChange(accountId: model.accountId, currentMasterPassword: masterPassword, newEmail: address)) {
		// Without mail nobody proves the new address, so the person looks at it once more.
		case .succeeded(.emailChangePrepared(let needsCode)): if needsCode { isCodeSent = true } else { isAsking = true }
		case .failed(let error) where error.code == .credentialsRejected: problem = (2, .errorMasterPasswordWrong)
		case .failed(let error): problem = (1, error.code.said(or: .emailRefused))
		case .succeeded: problem = (1, .emailRefused)
		}
	}

	private func changeEmail(_ code: String?) async {
		isBusy = true
		defer { (isBusy, isAsking) = (false, false) }
		switch await model.change(.email(code: code, newEmail: address), with: masterPassword, refused: code == nil ? .emailRefused : .recoverCodeWrong) {
		case .unknown: problem = (code == nil ? 1 : 3, .emailUnknown(email: address))
		case .wrongPassword: (isCodeSent, problem) = (false, (2, .errorMasterPasswordWrong))
		case .refused(let text): problem = (code == nil ? 1 : 3, text)
		case .locked: break
		case .changed:
			model.messages.say(.emailChanged(email: address))
			if case .success(let sheet) = await model.prepareSheet(.recoveryKey, with: masterPassword) { return self.sheet = sheet }
			model.messages.say(.kitIsDue)
			dismiss()
		}
	}
}

/// The own eight words. Whoever gives this person a Vault can look at the same ones.
struct WordsSheet: View {
	let team: TeamModel

	var body: some View {
		AccountSheet(title: .ownWords) {
			Paragraph(.ownWordsWhat)
			KeyWordsView(model: team, userId: nil)
			Paragraph(.ownWordsNoPassword)
		}
	}
}

/// Where somebody is signed in.
struct DevicesSheet: View {
	private struct Doomed: Identifiable {
		let device: DeviceSession
		var id: String { device.id }
	}

	let model: AccountModel
	let onChangePassword: () -> Void
	@State private var doomed: Doomed?
	@State private var naming: String?
	@State private var name = ""
	@State private var signedOut: String?
	@Environment(\.dismiss) private var dismiss
	@Environment(\.look) private var look

	var body: some View {
		AccountSheet(title: .devices, isBusy: model.busyDevice != nil) {
			if let devices = model.devices {
				VStack(spacing: 0) {
					ForEach(Array(devices.enumerated()), id: \.element.id) { index, device in
						line(device).overlay(alignment: .top) { if index > 0 { look.line.frame(height: 1) } }
					}
				}
				if let signedOut { gone(signedOut) } else { Paragraph(devices.count > 1 ? .devicesLost : .devicesNowhereElse) }
			} else if model.areDevicesUnknown {
				Paragraph(.devicesUnknownText, lead: "\(String(localized: .devicesUnknown)).")
				Button { Task { await model.readDevices() } } label: { Text(.tryAgain) }.bitteryButton()
			} else {
				Spinner().accessibilityLabel(Text(.devicesLoading))
			}
		}
		.task { await model.readDevices() }
		.question(isPresented: Binding { doomed != nil } set: { if !$0 { doomed = nil } }) {
			if let device = doomed?.device {
				Question(
					title: .deviceSignOutQuestion(name: device.name), text: .deviceSignOutText, confirm: .deviceSignOut, cancel: .cancel, isDangerous: true,
					busy: model.busyDevice == device.id ? .deviceSignOutBusy : nil,
					onConfirm: {
						Task {
							if await model.signOut(device) { signedOut = device.name }
							doomed = nil
						}
					}
				) {}
			}
		}
	}

	private func line(_ device: DeviceSession) -> some View {
		let kind = "\(device.platform) \(device.osName ?? "")".lowercased()
		let sign: ImageResource =
			["mobile", "ios", "android"].contains(where: kind.contains) ? .lucideSmartphone
			: kind.contains("windows") || kind.contains("linux") ? .lucideMonitor : .lucideLaptop
		return HStack(alignment: .top, spacing: 12) {
			Sign(sign).foregroundStyle(look.inkQuiet).padding(.top, 14)
			VStack(alignment: .leading, spacing: 0) {
				if naming == device.id {
					Field(label: .deviceName, text: $name).onSubmit { rename(device) }
					HStack(spacing: 8) {
						Button { naming = nil } label: { Text(.cancel) }.bitteryButton()
						Button { rename(device) } label: { Text(.save) }.bitteryButton(.main, busy: model.busyDevice == device.id ? .saving : nil)
					}
					.padding(.top, 8)
				} else {
					let last = device.isCurrentSession ? String(localized: .deviceThis) : String(localized: .deviceLast(when: ago(device.lastActiveAt)))
					Text(verbatim: device.name).writing(.row.medium).padding(.top, 12)
					Text(verbatim: [last, device.software, device.ipAddress].compactMap(\.self).joined(separator: ", ")).writing(.small).foregroundStyle(look.inkSoft)
					HStack(spacing: 8) {
						Button { (naming, name) = (device.id, device.deviceName ?? "") } label: { Sign(.lucidePencil, size: 16) }.bitteryButton()
							.accessibilityLabel(Text(.deviceRename(name: device.name)))
						if !device.isCurrentSession {
							Button { doomed = Doomed(device: device) } label: { Text(.deviceSignOut) }.bitteryButton()
								.accessibilityLabel(Text(.deviceSignOutNamed(name: device.name)))
						}
					}
					.padding(.vertical, 4)
				}
			}
			.frame(maxWidth: .infinity, alignment: .leading)
		}
	}

	private func rename(_ device: DeviceSession) {
		let written = String(name.trimmingCharacters(in: .whitespaces).prefix(100))
		if written.isEmpty || written == device.deviceName { return naming = nil }
		Task { if await model.rename(device, to: written) { naming = nil } }
	}

	private func gone(_ name: String) -> some View {
		VStack(alignment: .leading, spacing: 8) {
			Paragraph(.deviceSignedOutText, lead: .deviceSignedOut(name: name))
			Paragraph(.deviceWasOpenText, lead: .deviceWasOpen)
			Button {
				dismiss()
				onChangePassword()
			} label: { Text(.passwordChange) }.bitteryButton(.normal, .wide)
		}
		.padding(16)
		.surface(.inner, look.well, look.shadowWell)
	}
}

/// Only this setting says that Travel mode is on. Nothing else in the app may tell that something is missing.
struct TravelSheet: View {
	let model: AccountModel
	let vaults: [VaultProjection]
	let isOn: Bool
	@State private var staying: Set<String>
	@State private var masterPassword = ""
	@State private var problem: LocalizedStringResource?
	@State private var isBusy = false
	@State private var isChoosing = false
	@Environment(\.dismiss) private var dismiss
	@Environment(\.look) private var look

	init(model: AccountModel, vaults: [VaultProjection], isOn: Bool) {
		(self.model, self.vaults, self.isOn) = (model, vaults, isOn)
		_staying = State(initialValue: Set(vaults.filter { !$0.isShared }.map(\.vaultId)))
	}

	var body: some View {
		AccountSheet(title: .travel, isBusy: isBusy) { if isOn { end } else { begin } }
			.sheet(isPresented: $isChoosing) { VaultsChooser(title: .travelChoose, vaults: vaults, chosen: staying) { staying = $0 } }
	}

	@ViewBuilder private var begin: some View {
		let going = vaults.count { !staying.contains($0.vaultId) }
		Paragraph(.travelText)
		VStack(alignment: .leading, spacing: 6) {
			Text(.travelStays).writing(.small).foregroundStyle(look.inkQuiet)
			ForEach(vaults.filter { staying.contains($0.vaultId) }, id: \.vaultId) { vault in
				HStack(spacing: 10) {
					VaultSign(vault: vault, size: 18)
					Text(verbatim: vault.name).writing(.row)
				}
				.frame(minHeight: 36)
			}
			Button { isChoosing = true } label: { Label { Text(.vault) } icon: { Sign(.lucidePlus, size: 16) } }.bitteryButton()
			Text(going == 0 ? .travelNothingGoes : going == 1 ? .travelGoesOne : .travelGoes(count: "\(going)")).writing(.small).foregroundStyle(look.inkQuiet)
		}
		if let problem { Problem(problem) }
		Button { Task { await start() } } label: { Text(.travelBegin) }.bitteryButton(.main, .wide, busy: isBusy ? .travelBeginBusy : nil).disabled(going == 0)
	}

	@ViewBuilder private var end: some View {
		Paragraph(.travelOnText)
		Field(label: .masterPassword, text: $masterPassword, error: problem, isSecret: true).onChange(of: masterPassword) { problem = nil }
			.onSubmit { Task { await stop() } }
		Button { Task { await stop() } } label: { Text(.travelEnd) }.bitteryButton(.main, .wide, busy: isBusy ? .travelEndBusy : nil)
	}

	private func start() async {
		if isBusy { return }
		(isBusy, problem) = (true, nil)
		defer { isBusy = false }
		// Before the first Vault goes. What stays comes back with the next look at the Items.
		await Suggestions.shared.empty()
		switch await model.core.request(.enableTravelMode(accountId: model.accountId, stayingVaultIds: vaults.map(\.vaultId).filter(staying.contains))) {
		case .succeeded(.travelMode(_, .confirmed)):
			model.messages.say(.travelOnNow)
			dismiss()
		case .succeeded: problem = .travelUnknown
		case .failed(let error): problem = error.code.text
		}
	}

	private func stop() async {
		if isBusy { return }
		if masterPassword.isEmpty { return problem = .masterPasswordMissing }
		isBusy = true
		defer { isBusy = false }
		switch await model.core.request(.disableTravelMode(accountId: model.accountId, masterPassword: masterPassword)) {
		case .succeeded(.travelMode(_, .confirmed)):
			model.messages.say(.travelOffNow)
			dismiss()
		// The Server says no in the same way to a wrong password and to an old sign-in.
		case .succeeded(.travelMode(_, .retryRequired)): problem = .travelStillOn
		case .succeeded: problem = .travelUnknown
		case .failed(let error): problem = error.code.said(or: .errorMasterPasswordWrong)
		}
	}
}

/// Core deletes the Account at the Server and then on this Device.
struct DeleteSheet: View {
	let model: AccountModel
	let vaults: [VaultProjection]
	let email: String
	/// The page is gone by then, so somebody else says it.
	let onDeleted: () -> Void
	@State private var count = 0
	@State private var masterPassword = ""
	@State private var problem: LocalizedStringResource?
	@State private var isBusy = false
	@Environment(\.look) private var look

	private var mine: [VaultProjection] { vaults.filter { $0.peopleCount <= 1 } }

	var body: some View {
		AccountSheet(title: .accountDelete, isBusy: isBusy) {
			Text(.accountDeleteAll).writing(.row.medium)
			if !mine.isEmpty {
				let names = mine.map(\.name)
				let words = names.count > 3 ? Array(names.prefix(2)) + [String(localized: .vaultsMoreCount(count: "\(names.count - 2)"))] : names
				let which = words.formatted(.list(type: .and))
				Paragraph(count == 1 ? .accountDeleteItemsOne(vaults: which) : .accountDeleteItems(count: "\(count)", vaults: which))
			}
			if mine.count < vaults.count { Paragraph(.accountDeleteShared) }
			Paragraph(.accountDeleteFinal)
			Field(label: .masterPassword, text: $masterPassword, error: problem, isSecret: true).onChange(of: masterPassword) { problem = nil }
			Button { Task { await delete() } } label: { Text(.accountDelete) }.bitteryButton(.danger, .wide, busy: isBusy ? .accountDeleteBusy : nil)
		}
		.task {
			let mine = Set(mine.map(\.vaultId))
			await model.core.watch(.itemList(accountId: model.accountId, place: .everything, sorting: nil, utcOffsetMinutes: 0)) {
				if case .itemList(let list)? = $0 { count = list.sections.flatMap(\.items).count { mine.contains($0.vaultId) } }
			}
		}
	}

	private func delete() async {
		if isBusy { return }
		if masterPassword.isEmpty { return problem = .masterPasswordMissing }
		isBusy = true
		defer { isBusy = false }
		switch await model.core.request(.deleteAccount(accountId: model.accountId, confirmEmail: email, masterPassword: masterPassword)) {
		case .succeeded(.accountDeletion(.deleted)): onDeleted()
		case .succeeded(.accountDeletion(.blocked)): problem = .accountDeleteBlocked
		case .succeeded(.accountDeletion(.confirmationEmailMismatch)): problem = .accountDeleteOtherEmail
		case .succeeded: problem = .accountNotDeleted
		case .failed(let error) where error.code.mayHaveCounted: problem = .accountDeleteUnknown
		case .failed(let error): problem = error.code.said(or: .accountNotDeleted)
		}
	}
}
