import AuthenticationServices
import SwiftUI

/// Filling in other apps and in the browser. iOS turns it on, and Bittery only leads there.
struct AutoFillSetting: View {
	let onChange: () -> Void
	@State private var isOn: Bool?
	@State private var suggests = Home.suggests == true
	@State private var isAsking = false
	@Environment(\.scenePhase) private var phase
	@Environment(\.look) private var look

	var body: some View {
		SettingLine(name: .autofill) {
			VStack(alignment: .leading, spacing: 8) {
				if isOn == false {
					Text(.autofillOff).writing(.small).foregroundStyle(look.inkQuiet)
					Button { Task { await turnOn() } } label: { Text(.autofillTurnOn) }.bitteryButton()
				} else if isOn == true {
					Toggle(isOn: Binding { suggests } set: { $0 ? isAsking = true : choose(false) }) { Text(.autofillSuggestYes).writing(.row) }
						.tint(look.main)
				}
			}
			.frame(maxWidth: .infinity, alignment: .leading)
		}
		// Somebody may come back from the settings of iOS.
		.task(id: phase) { if phase == .active { await look(again: ()) } }
		.sheet(isPresented: $isAsking) {
			SuggestionsQuestion {
				isAsking = false
				choose(Home.suggests == true)
			}
		}
	}

	private func look(again _: Void) async {
		let isOnNow = await ASCredentialIdentityStore.shared.state().isEnabled
		// iOS forgets them when Bittery is turned off there.
		if isOnNow, isOn == false, Home.suggests == true { onChange() }
		(isOn, suggests) = (isOnNow, Home.suggests == true)
	}

	private func turnOn() async {
		isOn = await ASSettingsHelper.requestToTurnOnCredentialProviderExtension()
		if isOn == true { if Home.suggests == nil { isAsking = true } else { onChange() } }
	}

	private func choose(_ isOn: Bool) {
		(Home.suggests, suggests) = (isOn, isOn)
		onChange()
	}
}
