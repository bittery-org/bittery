import SwiftUI

/// The Vaults of the other Accounts. One that this Account can write to itself is only among its own, because the way
/// there would be a copy.
func elsewhere(_ item: ItemProjection, here: [VaultProjection], _ writable: [WritableVaultProjection]) -> [WritableVaultProjection] {
	let known = Set(here.map(\.vaultId) + [item.vaultId])
	return writable.filter { $0.accountId != item.accountId && !known.contains($0.vaultId) }
}

/// The Vault that an Item goes to, also one of another Account that is open here. It goes at once, because it can come back.
struct MoveChooser: View {
	let item: ItemProjection
	let here: [VaultProjection]
	let elsewhere: [WritableVaultProjection]
	let recent: [String]
	let root: RootModel
	let onMove: (VaultProjection) -> Void

	var body: some View {
		Chooser(
			title: .itemMoveTitle, ask: .vaultFind,
			choices: here.map { Choice(id: $0.vaultId, label: $0.name, alias: $0.shortForm) }
				+ elsewhere.map { Choice(id: id(of: $0), label: $0.name, alias: $0.shortForm, detail: owner(of: $0)) },
			first: recent.filter { $0 != item.vaultId }, chosen: nil,
			onChoose: { id in
				if let vault = here.first(where: { $0.vaultId == id }) { onMove(vault) }
				else if let vault = other(id) { Task { [root, item] in await root.move(item, to: vault) } }
			}
		) { id in
			if let vault = here.first(where: { $0.vaultId == id }) { VaultSign(vault: vault, size: 18) }
			else if let vault = other(id) { VaultSign(icon: vault.icon, color: vault.color, size: 18) }
		}
	}

	/// Two of the other Accounts can see the same Vault.
	private func id(of vault: WritableVaultProjection) -> String { "\(vault.accountId)/\(vault.vaultId)" }

	private func other(_ id: String) -> WritableVaultProjection? { elsewhere.first { self.id(of: $0) == id } }

	private func owner(of vault: WritableVaultProjection) -> String? {
		root.accounts.first { $0.accountId == vault.accountId }.map(root.label)
	}
}
