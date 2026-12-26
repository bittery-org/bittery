import SwiftUI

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
