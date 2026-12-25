import SwiftUI

/// "Oskar konnte 28 Passwörter sehen"
func couldSee(_ person: FormerMember, _ vaults: [VaultProjection]) -> LocalizedStringResource {
	let (name, count) = (firstName(person.name), person.passwords.count + person.handled)
	// With the Vault, if it was only one.
	if person.vaults.count == 1, let vault = vaults.first(where: { $0.vaultId == person.vaults[0].vaultId })?.name {
		return count == 1 ? .formerCouldSeeOneIn(name: name, vault: vault) : .formerCouldSeeIn(name: name, count: "\(count)", vault: vault)
	}
	return count == 1 ? .membersCouldSeeOne(name: name) : .membersCouldSee(name: name, count: "\(count)")
}

struct FormerNotice: View {
	let person: FormerMember
	let vaults: [VaultProjection]
	let model: TeamModel
	let onLook: () -> Void
	@State private var isAsking = false

	var body: some View {
		VaultNotice(
			sign: .lucideEye, title: couldSee(person, vaults),
			text: person.handled > 0 ? .formerSomeDone(done: "\(person.handled)", left: "\(person.passwords.count)") : .formerChangeThese
		) {
			HStack(spacing: 8) {
				Button(action: onLook) { Text(.formerLook) }.bitteryButton(.main)
				Button { isAsking = true } label: { Text(.formerHide) }.bitteryButton(.quiet)
			}
		}
		.padding(.horizontal, -16)
		.question(isPresented: $isAsking) {
			Question(
				title: .formerHideQuestion, text: .formerHideText(name: firstName(person.name)), confirm: .formerHide, cancel: .cancel, isDangerous: true,
				busy: model.isBusy(person.userId) ? .formerHiding : nil, onConfirm: { Task { if await model.hide(person) { isAsking = false } } }
			) {}
		}
	}
}

/// Which passwords somebody could see before they lost access, until each of them is changed or ticked off.
struct FormerPage: View {
	private enum Kind: Hashable { case protects(Protects), unsafe, rest }

	let userId: String
	let security: SecurityModel
	let model: TeamModel
	let vaults: [VaultProjection]
	let onChange: (String) -> Void
	let onTeam: () -> Void
	@Environment(\.look) private var look

	var body: some View {
		let person = security.report?.formerMembers.first { $0.userId == userId }
		ScrollView {
			VStack(alignment: .leading, spacing: 0) {
				if let person, !person.passwords.isEmpty { toDo(person) }
				else if security.report == nil { LoadingRows() }
				else {
					EmptyPlace(
						sign: .lucideCircleCheck, title: .formerAllDone, text: person.map { .formerAllDoneText(name: firstName($0.name)) } ?? .formerAllDoneNobody
					) { Button(action: onTeam) { Text(.importToTeam) }.bitteryButton(.normal, .big) }
				}
			}
			.padding(.horizontal, 16)
			.padding(.bottom, 24)
		}
		.navigationTitle(Text(verbatim: person?.name ?? ""))
		.navigationBarTitleDisplayMode(.inline)
	}

	@ViewBuilder private func toDo(_ person: FormerMember) -> some View {
		let names = Set(person.passwords.map(\.itemId))
		let all = (security.report?.seen ?? []).filter { names.contains($0.item.itemId) }
		let groups = grouped(all)
		let rest = groups.first { $0.kind == .rest }?.passwords.count ?? 0
		let important = all.count - rest
		VStack(alignment: .leading, spacing: 4) {
			Text(couldSee(person, vaults)).writing(.lead).accessibilityAddTraits(.isHeader)
			Text(verbatim: lead(important, rest, person.handled)).writing(.row).foregroundStyle(look.inkSoft)
		}
		.padding(.horizontal, Sizes.spacingInset)
		.padding(.vertical, 12)
		ForEach(groups, id: \.kind) { group in
			HStack(spacing: 6) {
				Text(group.kind == .rest && groups.count == 1 ? .formerOnly : word(group.kind)).writing(.small.strong).foregroundStyle(look.inkSoft)
				Text(verbatim: "\(group.passwords.count)" + (group.kind == .rest && important > 0 ? " · \(String(localized: .formerCanWait))" : ""))
					.writing(.small).foregroundStyle(look.inkQuiet)
			}
			.accessibilityElement(children: .combine)
			.accessibilityAddTraits(.isHeader)
			.padding(.horizontal, Sizes.spacingInset).padding(.top, 20).padding(.bottom, 8)
			LazyVStack(spacing: 0) {
				ForEach(Array(group.passwords.enumerated()), id: \.element.item.itemId) { index, password in
					row(password, person)
						.overlay(alignment: .top) { if index > 0 { RowLine() } }
						.background { Paper(isFirst: index == 0, isLast: index == group.passwords.count - 1) }
				}
			}
		}
		Text(.formerMoved).writing(.small).foregroundStyle(look.inkQuiet).padding(.horizontal, Sizes.spacingInset).padding(.top, 20)
	}

	/// Core has put what matters most first.
	private func grouped(_ passwords: [ReportedPassword]) -> [(kind: Kind, passwords: [ReportedPassword])] {
		var groups: [(kind: Kind, passwords: [ReportedPassword])] = []
		for password in passwords {
			let kind: Kind = password.protects.map(Kind.protects) ?? (security.group(of: password.item.itemId) == nil ? .rest : .unsafe)
			if groups.last?.kind == kind { groups[groups.count - 1].passwords.append(password) } else { groups.append((kind, [password])) }
		}
		return groups
	}

	private func lead(_ important: Int, _ rest: Int, _ handled: Int) -> String {
		var words =
			important == 0 ? String(localized: .formerBeginAnywhere)
			: String(localized: important == 1 ? .formerBeginOne : .formerBegin(count: "\(important)")) + (rest > 0 ? String(localized: .formerRestWaits) : ".")
		if handled > 0 { words += " " + String(localized: .formerDone(count: "\(handled)")) }
		return words
	}

	private func word(_ kind: Kind) -> LocalizedStringResource {
		switch kind {
		case .protects(.money): .formerMoney
		case .protects(.home): .formerHome
		case .protects(.server): .formerServer
		case .protects(.domain): .formerDomain
		case .protects(.accounts): .formerAccounts
		case .protects(.code): .formerCode
		case .protects(.person): .formerPerson
		case .protects(.files): .formerFiles
		case .unsafe: .formerUnsafe
		case .rest: .formerRest
		}
	}

	private func row(_ password: ReportedPassword, _ person: FormerMember) -> some View {
		let sameAs = person.passwords.first { $0.itemId == password.item.itemId }?.sameAs
		let same = sameAs.flatMap { id in security.report?.seen.first { $0.item.itemId == id }?.item.title }
		return HStack(spacing: 4) {
			Button { onChange(password.item.itemId) } label: {
				HStack(spacing: Sizes.spacingMid) {
					ItemTile(item: password.item)
					VStack(alignment: .leading, spacing: 0) {
						Text(verbatim: password.item.title).writing(.row.medium).lineLimit(1)
						Text(verbatim: same.map { String(localized: .formerSameAs(title: $0)) } ?? password.word()).writing(.small).foregroundStyle(look.inkSoft).lineLimit(1)
					}
					Spacer(minLength: 0)
				}
				.frame(minHeight: Sizes.spacingRow)
				.contentShape(.rect)
			}
			.buttonStyle(PressedStyle())
			.accessibilityElement(children: .combine)
			Button { Task { await model.tickOff(password.item) } } label: {
				Sign(.lucideCheck).foregroundStyle(look.inkQuiet).frame(width: 44, height: 44).contentShape(.rect)
			}
			.buttonStyle(PressedStyle())
			.accessibilityLabel(Text(.formerTick(title: password.item.title)))
		}
		.padding(.leading, Sizes.spacingInset)
		.padding(.trailing, 6)
	}
}
