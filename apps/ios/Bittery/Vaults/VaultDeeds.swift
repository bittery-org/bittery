import SwiftUI

struct VaultLook: Equatable {
	var name = ""
	var icon = "folder"
	var color = VaultColor.teal
	/// Empty if it has none.
	var shortForm = ""
}

/// Items that nobody could open after a new key.
struct UnreadableItems {
	let count: Int
	let vault: VaultProjection
	let onLook: () -> Void
}

/// What somebody does with a whole Vault. It lives above the pages, which are often gone before the answer is there.
@MainActor @Observable
final class VaultDeeds {
	/// The Vaults and the people with whom something is going on.
	private var busy: Set<String> = []
	var unreadable: UnreadableItems?
	let memory: VaultMemory
	private let core: any CoreClient
	private let accountId: String
	private let messages: Messages

	init(core: any CoreClient, accountId: String, messages: Messages, memory: VaultMemory? = nil) {
		(self.core, self.accountId, self.messages) = (core, accountId, messages)
		self.memory = memory ?? VaultMemory(accountId: accountId)
	}

	func isBusy(_ id: String) -> Bool { busy.contains(id) }

	/// Answers with the ID of the new Vault. Core has it at once, and the picture and the people follow when the
	/// Server has it, too.
	func make(_ look: VaultLook, picture: OwnPicture? = nil, people: [TeamPageMember] = []) async -> String? {
		let request = RuntimeRequest.createVault(
			accountId: accountId, color: look.color, icon: look.icon, name: look.name,
			shortForm: look.shortForm.isEmpty ? nil : look.shortForm, vaultType: people.isEmpty ? .personal : .shared)
		guard case .vaultCreationAccepted(_, _, let vaultId)? = await answer(to: request) else { return nil }
		Task {
			if let picture, case .failed(let error) = await core.request(.setVaultImage(accountId: accountId, image: picture.text, vaultId: vaultId)),
				error.code != .cancelled
			{
				messages.problem(.vaultNoPicture)
			}
			if !people.isEmpty { await give(people, [NamedVaultAccess(name: look.name, role: .member, vaultId: vaultId)]) }
		}
		return vaultId
	}

	/// The picture needs the Server and may be refused. It goes first, so that a refusal leaves the whole Vault as it
	/// was. Everything else may wait for a connection.
	func change(_ vault: VaultProjection, to look: VaultLook, picture: OwnPicture?, isPictureGone: Bool) async -> Bool {
		let id = vault.vaultId
		if let picture {
			if await answer(to: .setVaultImage(accountId: accountId, image: picture.text, vaultId: id)) == nil { return false }
		} else if isPictureGone, await answer(to: .removeVaultImage(accountId: accountId, vaultId: id)) == nil {
			return false
		}
		let before = VaultLook(vault)
		if look != before {
			let shortForm: VaultTextPatch =
				look.shortForm == before.shortForm ? .unchanged : look.shortForm.isEmpty ? .clear : .set(look.shortForm)
			let request = RuntimeRequest.updateVault(
				accountId: accountId, color: look.color == before.color ? nil : look.color,
				icon: look.icon == before.icon ? .unchanged : .set(look.icon), name: look.name == before.name ? nil : look.name,
				shortForm: shortForm, vaultId: id)
			if await answer(to: request) == nil { return false }
		}
		messages.say(.itemChangesSaved)
		return true
	}

	/// Every person gets every Vault.
	func give(_ people: [TeamPageMember], _ vaults: [NamedVaultAccess]) async {
		await run(people.map(\.userId)) {
			let request = RuntimeRequest.giveAccess(
				accountId: accountId, userIds: people.map(\.userId), vaults: vaults.map { VaultAccess(role: $0.role, vaultId: $0.vaultId) })
			guard case .accessGiven(let results)? = await answer(to: request) else { return }
			let refused = results.filter { $0.refused != nil }
			let pairs = refused.isEmpty ? results : refused
			let names = people.filter { person in pairs.contains { $0.userId == person.userId } }.map { firstName($0.name) }
			let which = vaults.filter { vault in pairs.contains { $0.vaultId == vault.vaultId } }.map(\.name)
			let places = which.count > 2 ? String(localized: .accessMoreVaults(count: "\(which.count)")) : peopleWord(which)
			let who = peopleWord(names)
			if refused.isEmpty {
				messages.say(names.count == 1 ? .accessGivenOne(people: who, vaults: places) : .accessGiven(people: who, vaults: places))
			} else {
				messages.problem(names.count == 1 ? .accessRefusedOne(people: who, vaults: places) : .accessRefused(people: who, vaults: places))
			}
		}
	}

	func changeRole(of userId: String, in vaultId: String, to role: VaultRole) async {
		await run([userId]) { _ = await answer(to: .updateVaultMemberRole(accountId: accountId, role: role, userId: userId, vaultId: vaultId)) }
	}

	func remove(_ member: VaultMemberProjection, from vault: VaultProjection) async {
		await run([member.userId]) {
			let request = RuntimeRequest.removeVaultMember(accountId: accountId, userId: member.userId, vaultId: vault.vaultId)
			guard case .memberRemoved(let membersChanged, let due, let dueForOthers)? = await answer(to: request) else { return }
			let rest: LocalizedStringResource? =
				membersChanged ? .membersStrangersFirst : !due.isEmpty || dueForOthers > 0 ? .membersKeyDue : nil
			let done = LocalizedStringResource.membersRemoved(name: firstName(member.name), vault: vault.name)
			messages.say(rest.map { "\(String(localized: done)). \(String(localized: $0))" } ?? done)
		}
	}

	/// `onLook` shows who is in the Vault, when somebody has come into it meanwhile.
	func replaceKey(of vault: VaultProjection, leaving count: Int = 0, onLook: @escaping () -> Void) async {
		await run([vault.vaultId]) {
			switch await core.request(.replaceVaultKey(acceptedUnreadable: count, accountId: accountId, vaultId: vault.vaultId)) {
			case .succeeded(.vaultKeyLeavesUnreadable(let count, _)):
				unreadable = UnreadableItems(count: count, vault: vault, onLook: onLook)
			case .succeeded: messages.say(.vaultKeyNoticeToastReplaced)
			case .failed(let error) where error.code == .vaultMembersChanged: onLook()
			case .failed(let error): tell(error.code)
			}
		}
	}

	func confirmKey(_ keyId: String, of vault: VaultProjection) async -> Bool {
		await done(vault.vaultId, .confirmVaultKey(accountId: accountId, keyId: keyId, vaultId: vault.vaultId)) {
			memory.refuse(keyId, false)
			messages.say(.keyTalkConfirmed(vault: vault.name))
		}
	}

	/// The person has looked at the list and says that these people belong in the Vault.
	func confirm(_ people: [VaultMemberProjection], in vault: VaultProjection) async {
		await run([vault.vaultId]) {
			_ = await answer(to: .confirmVaultMembers(accountId: accountId, userIds: people.map(\.userId), vaultId: vault.vaultId))
		}
	}

	/// From a Vault of one's own to one that others can see, and back while nobody else is in it.
	func share(_ vault: VaultProjection, _ isShared: Bool) async -> Bool {
		let request = RuntimeRequest.convertVaultType(accountId: accountId, vaultId: vault.vaultId, vaultType: isShared ? .shared : .personal)
		return await done(vault.vaultId, request) { if !isShared { messages.say(.vaultUnshared(vault: vault.name)) } }
	}

	/// What goes with the Vault. The list does not show all of it.
	struct Goes: Equatable {
		let items, trashed: Int

		var words: LocalizedStringResource {
			let count = items + trashed
			if count == 0 { return .vaultDeleteEmpty }
			if items == 0 { return trashed == 1 ? .vaultDeleteOnlyTrashOne : .vaultDeleteOnlyTrash(trashed: "\(trashed)") }
			if trashed > 0 { return .vaultDeleteWithTrash(count: "\(count)", trashed: "\(trashed)") }
			return count == 1 ? .vaultDeleteOne : .vaultDeleteMany(count: "\(count)")
		}

		/// Nobody loses anything with an empty Vault, so it does not matter how many see it.
		func sentence(for people: Int) -> String {
			let what = String(localized: words)
			return people > 1 && items + trashed > 0 ? String(localized: .vaultDeleteForAll(what: what, count: "\(people)")) : "\(what)."
		}
	}

	func goesWith(_ vault: VaultProjection) async -> Goes? {
		switch await core.request(.countVaultItems(accountId: accountId, vaultId: vault.vaultId)) {
		case .succeeded(.vaultItemsCounted(let items, let trashed)): return Goes(items: items, trashed: trashed)
		case .failed(let error): messages.problem(error.text)
		case .succeeded: messages.problem(.mobileErrorUnexpected)
		}
		return nil
	}

	/// Only what the person has read goes. It is noted here. The Server may only hear of it later, and can still refuse.
	func delete(_ vault: VaultProjection, _ goes: Goes) async -> Bool {
		await done(vault.vaultId, .deleteVault(accountId: accountId, items: goes.items, trashed: goes.trashed, vaultId: vault.vaultId)) {
			messages.say(.vaultWillBeDeleted(vault: vault.name))
		}
	}

	private func done(_ id: String, _ request: RuntimeRequest, _ then: () -> Void) async -> Bool {
		var isDone = false
		await run([id]) {
			if await answer(to: request) == nil { return }
			isDone = true
			then()
		}
		return isDone
	}

	/// Never twice at the same time for the same Vault or person.
	private func run(_ ids: [String], _ work: () async -> Void) async {
		if ids.contains(where: isBusy) { return }
		busy.formUnion(ids)
		await work()
		busy.subtract(ids)
	}

	/// Nothing when it did not work, and then that is said.
	private func answer(to request: RuntimeRequest) async -> RuntimeResponse? {
		switch await core.request(request) {
		case .succeeded(let response): return response
		case .failed(let error):
			tell(error.code)
			return nil
		}
	}

	private func tell(_ code: RuntimeErrorCode) { if code != .cancelled { messages.problem(code.text) } }
}

extension VaultLook {
	init(_ vault: VaultProjection) {
		self.init(name: vault.name, icon: vault.icon ?? "folder", color: vault.color, shortForm: vault.shortForm ?? "")
	}
}
