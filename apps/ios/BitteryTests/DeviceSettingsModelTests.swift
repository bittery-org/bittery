import Testing
@testable import Bittery

@MainActor
struct DeviceSettingsModelTests {
	private func open(_ id: String) -> AccountStatus {
		var account = AccountStatus.lena
		(account.accountId, account.access) = (id, .unlocked)
		return account
	}

	@Test func whatSomebodyChoosesIsKeptForThisAccount() async {
		let core = FakeCore(accounts: [open("lena"), open("jonas")])
		let messages = Messages()
		func read(_ id: String) async -> DeviceSettingsModel {
			let model = DeviceSettingsModel(core: core, accountId: id, messages: messages)
			await model.read()
			return model
		}
		let model = await read("lena")
		#expect(model.lockAfter == 600_000 && !model.usesBiometrics)
		await model.lock(after: DeviceSettingsModel.never)
		await model.useBiometrics(true)
		await model.askAgain(after: DeviceSettingsModel.periods[0])
		#expect(messages.shown == nil)
		let (again, other) = (await read("lena"), await read("jonas"))
		#expect(again.lockAfter == DeviceSettingsModel.never && again.usesBiometrics)
		#expect(other.lockAfter == 600_000 && !other.usesBiometrics)
		// This one holds for the whole Device.
		#expect(again.reentryAfter == DeviceSettingsModel.periods[0] && other.reentryAfter == again.reentryAfter)
	}

	@Test func aKeyThatTheSystemDoesNotMakeIsToldAndTheSwitchStaysOff() async {
		let messages = Messages()
		let model = DeviceSettingsModel(core: FakeCore(accounts: [open("lena")], makesNoKey: true), accountId: "lena", messages: messages)
		await model.read()
		await model.useBiometrics(true)
		#expect(!model.usesBiometrics)
		#expect(messages.shown?.text == .errorNotApplied)
	}

	@Test func aLockThatWasFasterLeavesTheSwitchAsItWas() async {
		let messages = Messages()
		let model = DeviceSettingsModel(core: FakeCore(), accountId: "lena", messages: messages)
		await model.read()
		await model.useBiometrics(true)
		#expect(!model.usesBiometrics)
		#expect(messages.shown?.text == .errorUnlockAgain)
	}
}
