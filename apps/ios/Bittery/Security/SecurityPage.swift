import SwiftUI

/// Which passwords somebody should change, and the way to change each of them.
struct SecurityPage: View {
	let model: SecurityModel
	let vaults: [VaultProjection]
	let onLostDevice: () -> Void
	let onChange: (String) -> Void
	@Environment(\.look) private var look

	var body: some View {
		ScrollView {
			VStack(alignment: .leading, spacing: 0) {
				if let report = model.report {
					content(report)
					LostDevice(onOpen: onLostDevice)
				} else {
					LoadingRows()
				}
			}
			.padding(.horizontal, 16)
			.padding(.bottom, 24)
		}
		.navigationTitle(Text(.security))
		.toolbarTitleDisplayMode(.inlineLarge)
	}

	@ViewBuilder private func content(_ report: PasswordReportProjection) -> some View {
		if report.total == 0 {
			EmptyPlace(sign: .lucideShield, title: .securityNothing)
		} else if report.toChange == 0, model.isLeakCheckComplete {
			EmptyPlace(
				sign: .lucideShieldCheck, title: .securityAllGood,
				text: report.total == 1 ? .securityAllCheckedOne : .securityAllChecked(count: "\(report.total)"))
			LeakState(model: model, leaks: report.leaks)
		} else {
			if report.toChange == 0 {
				head(.securityAllStrong, report.total == 1 ? .securityAllGoodOne : .securityAllGoodText(count: "\(report.total)"))
			} else {
				head(
					report.toChange == 1 ? .securityChangeOne : .securityChange(count: "\(report.toChange)"),
					model.isLeakCheckComplete ? .securityLeadChecked(count: "\(report.total)") : .securityLead(count: "\(report.total)"))
			}
			if !report.leaks.isOn { LeakQuestion(model: model) }
			ForEach(report.groups, id: \.passwords.first?.item.itemId) { group in rows(group) }
			LeakState(model: model, leaks: report.leaks)
		}
	}

	private func head(_ title: LocalizedStringResource, _ lead: LocalizedStringResource) -> some View {
		VStack(alignment: .leading, spacing: 4) {
			Text(title).writing(.lead).accessibilityAddTraits(.isHeader)
			Text(lead).writing(.row).foregroundStyle(look.inkSoft)
		}
		.padding(.horizontal, Sizes.spacingInset)
		.padding(.vertical, 12)
	}

	private func rows(_ group: PasswordGroup) -> some View {
		VStack(alignment: .leading, spacing: 0) {
			Text(verbatim: heading(group)).writing(.small.strong).foregroundStyle(look.inkSoft).accessibilityAddTraits(.isHeader)
				.padding(.horizontal, Sizes.spacingInset)
				.padding(.top, 20)
				.padding(.bottom, 8)
			LazyVStack(spacing: 0) {
				ForEach(Array(group.passwords.enumerated()), id: \.element.item.itemId) { index, password in
					Button { onChange(password.item.itemId) } label: { row(password, isLeaked: group.problem == .leaked) }
						.buttonStyle(PressedStyle())
						.overlay(alignment: .top) { if index > 0 { RowLine() } }
						.background { Paper(isFirst: index == 0, isLast: index == group.passwords.count - 1) }
				}
			}
		}
	}

	/// Inside one Vault the heading says it, and the rows do not have to.
	private func heading(_ group: PasswordGroup) -> String {
		switch group.problem {
		case .leaked: return String(localized: .securityLeaked)
		case .weak: return String(localized: .securityGuessable)
		case .reused:
			let (count, ids) = ("\(group.passwords.count)", Set(group.passwords.map(\.item.vaultId)))
			let vault = ids.count == 1 ? vaults.first { $0.vaultId == ids.first }?.name : nil
			let same: LocalizedStringResource = vault.map { .securitySameIn(count: count, vault: $0) } ?? .securitySame(count: count)
			let rest = group.isAlsoWeak ? String(localized: .securitySameWeak) : count == "2" ? String(localized: .securitySameOneIsEnough) : "."
			return String(localized: same) + rest
		}
	}

	private func row(_ password: ReportedPassword, isLeaked: Bool) -> some View {
		HStack(spacing: Sizes.spacingMid) {
			ItemTile(item: password.item)
			VStack(alignment: .leading, spacing: 0) {
				Text(verbatim: password.item.title.isEmpty ? String(localized: .untitled) : password.item.title).writing(.row.medium).lineLimit(1)
				Group {
					if model.taken(for: password.item.itemId) != nil { Text(.changeWaits).foregroundStyle(look.ink) }
					else if isLeaked { Text(.securityInLeak).fontWeight(.medium).foregroundStyle(look.dangerInk) }
					else { Text(verbatim: password.word()).foregroundStyle(look.inkSoft) }
				}
				.writing(.small)
				.lineLimit(1)
			}
			Spacer(minLength: 0)
			Text(.securityChangeIt).writing(.small.medium).foregroundStyle(look.inkSoft)
			Sign(.lucideChevronRight, size: 14).foregroundStyle(look.inkQuiet)
		}
		.padding(.horizontal, Sizes.spacingInset)
		.frame(minHeight: Sizes.spacingRow)
		.contentShape(.rect)
		.accessibilityElement(children: .combine)
	}
}

/// Asks before anything leaves this Device, and says what the service learns.
private struct LeakQuestion: View {
	let model: SecurityModel
	@Environment(\.look) private var look

	var body: some View {
		VStack(alignment: .leading, spacing: 4) {
			Text(.leaksOff).writing(.row.medium).accessibilityAddTraits(.isHeader)
			Text(.leaksWhatLeaves).writing(.small).foregroundStyle(look.inkQuiet)
			Button { Task { await model.checkLeaks(true) } } label: { Text(.leaksTurnOn) }
				.bitteryButton(.normal, .wide, busy: model.isTurning ? .leaksTurningOn : nil)
				.padding(.top, 8)
		}
		.padding(16)
		.background { Paper(isFirst: true, isLast: true) }
	}
}

/// Below the passwords: when they were checked, how many were not, and the way to end it.
/// Whoever comes here because something went wrong may look for this.
private struct LostDevice: View {
	let onOpen: () -> Void
	@Environment(\.look) private var look

	var body: some View {
		Button(action: onOpen) {
			HStack(spacing: 8) {
				Sign(.lucideSmartphone, size: 16)
				Text(.securityLostDevice)
				Text(.securitySignOutThere).underline().foregroundStyle(look.inkSoft)
			}
			.writing(.small)
			.foregroundStyle(look.inkQuiet)
			.frame(minHeight: 44)
			.contentShape(.rect)
		}
		.buttonStyle(PressedStyle())
		.padding(.horizontal, Sizes.spacingInset)
		.padding(.top, 12)
	}
}

private struct LeakState: View {
	let model: SecurityModel
	let leaks: LeakProgress
	@Environment(\.look) private var look

	var body: some View {
		if leaks.isOn {
			VStack(alignment: .leading, spacing: 0) {
				Text(leaks.checkedAt.map { .leaksChecked(date: longDate($0)) } ?? .leaksNotYet)
				if leaks.unchecked > 0 {
					Text(leaks.unchecked == 1 ? .leaksOpenOne : .leaksOpen(count: "\(leaks.unchecked)")).fontWeight(.medium).foregroundStyle(look.ink)
				}
				Text(.leaksWhatLeaves)
				Button { Task { await model.checkLeaks(false) } } label: { Text(.leaksTurnOff).fontWeight(.medium).frame(minHeight: 44).contentShape(.rect) }
					.buttonStyle(PressedStyle())
					.disabled(model.isTurning)
			}
			.writing(.small)
			.foregroundStyle(look.inkQuiet)
			.padding(.horizontal, Sizes.spacingInset)
			.padding(.top, 20)
		}
	}
}
