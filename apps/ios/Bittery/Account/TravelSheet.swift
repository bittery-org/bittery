import SwiftUI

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
		case .failed(let error): problem = error.text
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
		case .failed(let error): problem = error.said(or: .errorMasterPasswordWrong)
		}
	}
}
