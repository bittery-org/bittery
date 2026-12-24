import SwiftUI

/// What somebody looks for. Core finds it, and only the answer to the last letters counts.
@MainActor @Observable
final class SearchModel {
	var query = "" { didSet { if written.isEmpty { found = nil } } }
	private(set) var found: ItemSearchResult?
	private(set) var foundFor = ""
	private let core: any CoreClient
	private let accountId: String

	init(core: any CoreClient, accountId: String) {
		(self.core, self.accountId) = (core, accountId)
	}

	var written: String { query.trimmingCharacters(in: .whitespacesAndNewlines) }

	/// In the Vault that somebody looks at first, if they do.
	func search(in vaultId: String?) async {
		let asked = written
		if asked.isEmpty { return }
		let answer = await core.request(.searchItems(accountId: accountId, query: asked, vaultId: vaultId))
		if asked != written || Task.isCancelled { return }
		if case .succeeded(.itemsFound(let found)) = answer { (self.found, foundFor) = (found, asked) } else { found = nil }
	}
}

extension ItemSearchResult {
	var isEmpty: Bool { here.isEmpty && elsewhere.isEmpty && vaults.isEmpty && tags.isEmpty && deleted.isEmpty && near.isEmpty }
}
