import Foundation

/// What this Device remembers about Vaults, so that no question begins again and none is forgotten. It holds IDs
/// and nothing else, and it goes with the sign-out.
@MainActor @Observable
final class VaultMemory {
	private struct Kept: Codable {
		var refusedKeys: Set<String> = []
		/// Who was in a Vault when somebody decided to replace its key.
		var known: [String: Set<String>] = [:]
		/// Which person waits for which Vault, where somebody does not want to be reminded.
		var hiddenWishes: Set<String> = []
	}

	private var kept: Kept { didSet { store.set(try? JSONEncoder().encode(kept), forKey: key) } }
	private let key: String
	private let store: UserDefaults

	init(accountId: String, store: UserDefaults = .standard) {
		(key, self.store) = (Self.key(accountId), store)
		kept = store.data(forKey: key).flatMap { try? JSONDecoder().decode(Kept.self, from: $0) } ?? Kept()
	}

	private static func key(_ accountId: String) -> String { "vaults.\(accountId)" }

	/// Whoever signs in anew is asked anew.
	static func forget(allBut accountIds: some Sequence<String>, store: UserDefaults = .standard) {
		let here = Set(accountIds.map(key))
		for key in store.dictionaryRepresentation().keys where key.hasPrefix("vaults.") && !here.contains(key) { store.removeObject(forKey: key) }
	}

	/// Somebody has said that nobody they know made this key. Core saves nothing with it either way.
	func isRefused(_ keyId: String) -> Bool { kept.refusedKeys.contains(keyId) }

	func refuse(_ keyId: String, _ isRefused: Bool = true) {
		if isRefused { kept.refusedKeys.insert(keyId) } else { kept.refusedKeys.remove(keyId) }
	}

	func isHidden(_ wish: String) -> Bool { kept.hiddenWishes.contains(wish) }
	func hide(_ wishes: [String]) { kept.hiddenWishes.formUnion(wishes) }

	/// Whoever came into the Vault while its key was to be replaced. The new key would go to them as well, so whoever
	/// replaces it has to see them first. Only a Vault that still needs its new key can have some.
	func strangers(in vault: VaultProjection) -> [VaultMemberProjection] {
		guard vault.keyRotationDue, let known = kept.known[vault.vaultId] else { return [] }
		return vault.members.filter { !known.contains($0.userId) }
	}

	func rememberKnown(_ vault: VaultProjection) { kept.known[vault.vaultId] = Set(vault.members.map(\.userId)) }

	/// The person has looked at the list.
	func acceptStrangers(_ vaultId: String) { kept.known[vaultId] = nil }
}
