import SwiftUI

extension OfflineStatus {
	/// How old this is: "10:12", and with its day if that was not today.
	fileprivate func state(
		today: (String) -> LocalizedStringResource, earlier: (String, String) -> LocalizedStringResource
	) -> LocalizedStringResource? {
		guard let date = completeAt.flatMap(moment) else { return nil }
		let time = date.formatted(date: .omitted, time: .shortened)
		return Calendar.current.isDateInToday(date) ? today(time) : earlier(date.formatted(date: .long, time: .omitted), time)
	}

	/// What somebody will see once they have unlocked.
	var onLockPage: LocalizedStringResource? {
		state(today: { .unlockOffline(time: $0) }, earlier: { .unlockOfflineDay(day: $0, time: $1) })
	}

	fileprivate var aboveList: LocalizedStringResource {
		state(today: { .offlineState(time: $0) }, earlier: { .offlineStateDay(day: $0, time: $1) }) ?? .offlineIncomplete
	}
}

/// What somebody changes waits here until they have entered something.
struct WaitingNotice: View {
	let text: LocalizedStringResource
	let action: LocalizedStringResource
	let onEnter: () -> Void
	var onReplace: (() -> Void)? = nil
	@Environment(\.look) private var look

	var body: some View {
		VStack(alignment: .leading, spacing: 4) {
			Text(text).writing(.small)
			Button(action: onEnter) { Text(action) }.bitteryButton()
			if let onReplace {
				Button(action: onReplace) { Text(.privatePairAgain) }.bitteryButton()
			}
		}
		.padding(.horizontal, 16)
		.padding(.vertical, 10)
		.frame(maxWidth: .infinity, alignment: .leading)
		.surface(.inner, look.quiet)
		.padding(.horizontal, 16)
	}
}

/// Above every list while the Server does not answer: how old this is, and that nothing is lost.
struct OfflineLine: View {
	let offline: OfflineStatus
	@Environment(\.look) private var look

	var body: some View {
		HStack(alignment: .firstTextBaseline, spacing: 8) {
			Sign(.lucideWifiOff, size: 16).alignmentGuide(.firstTextBaseline) { $0[.bottom] - 3 }
			(Text(.offline).fontWeight(.medium) + Text(verbatim: " ") + Text(offline.aboveList) + Text(verbatim: " ") + Text(.offlineChanges))
				.writing(.small)
		}
		.foregroundStyle(look.inkSoft)
		.padding(.horizontal, 16)
		.padding(.vertical, 10)
		.frame(maxWidth: .infinity, alignment: .leading)
		.surface(.inner, look.quiet)
		.padding(.horizontal, 16)
		.accessibilityElement(children: .combine)
	}
}
