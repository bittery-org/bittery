import Testing
@testable import Bittery

@MainActor
struct DeviceSettingsModelTests {
	@Test func whatSomebodyChoosesIsKept() async {
		let core = FakeCore()
		let messages = Messages()
		let model = DeviceSettingsModel(core: core, accountId: "lena", messages: messages)
		await model.read()
		#expect(model.lockAfter == 600_000 && !model.usesBiometrics)
		await model.lock(after: DeviceSettingsModel.never)
		await model.useBiometrics(true)
		#expect(messages.shown == nil)
		let again = DeviceSettingsModel(core: core, accountId: "lena", messages: messages)
		await again.read()
		#expect(again.lockAfter == DeviceSettingsModel.never && again.usesBiometrics)
	}

	@Test func aKeyThatTheSystemDoesNotMakeIsToldAndTheSwitchStaysOff() async {
		let messages = Messages()
		let model = DeviceSettingsModel(core: FakeCore(makesNoKey: true), accountId: "lena", messages: messages)
		await model.read()
		await model.useBiometrics(true)
		#expect(!model.usesBiometrics)
		#expect(messages.shown?.text == .errorNotApplied)
	}
}
