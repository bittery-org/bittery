import Foundation

/// One link for one person, or one for anybody who has it. Nothing else in Bittery knows it.
struct CreatedLink: Identifiable, Equatable {
	/// Whom it is for, or nothing if anybody may open it.
	let email: String?
	/// Only there once the Server has it.
	var url: String?
	var endsAt: Date?
	/// Why there is none.
	var problem: LocalizedStringResource?
	var isCopied = false
	var id: String { email ?? "" }
}

/// How long a link can be valid. The Server knows two weeks as well, but nobody needs five to choose from.
extension ShareExpiration {
	static let choices: [ShareExpiration] = [._1hour, ._1day, ._7days, ._30days]

	var seconds: TimeInterval {
		switch self {
		case ._1hour: 3_600
		case ._1day: 86_400
		case ._7days: 7 * 86_400
		case ._14days: 14 * 86_400
		case ._30days: 30 * 86_400
		}
	}
}

/// Hands an Item to somebody without Bittery, with a link.
@MainActor @Observable
final class ShareModel {
	/// Each gets a link of its own, and the Server makes 50 a day for one person.
	static let mostAddresses = 20

	var isForPeople = false
	private(set) var addresses: [String] = []
	/// What somebody is still writing.
	var written = "" { didSet { if written != oldValue { addressProblem = nil } } }
	private(set) var addressProblem: LocalizedStringResource?
	var validity = ShareExpiration._7days
	var isOnce = false
	var isNamed = true
	var hasCode: Bool
	/// Without mail the Server cannot ask one person for a code. As long as nobody knows, a link says itself that it does not work.
	private(set) var sendsMail = true
	private(set) var isCreating = false
	private(set) var problem: LocalizedStringResource?
	/// What the links say, from the first one on. Each person, each new try and the words about them read this and no
	/// longer what the switches say.
	struct Terms: Equatable {
		let validity: ShareExpiration
		let isOnce, isNamed, hasCode: Bool
	}
	private(set) var terms: Terms?
	private var made: [CreatedLink] = []
	/// From the first one on they are in sight.
	var links: [CreatedLink] { made.contains { $0.url != nil } ? made : [] }
	/// The ones from before that still open something.
	private(set) var open: [ShareLinkSummary] = []
	let item: ItemProjection
	private let core: any CoreClient

	init(core: any CoreClient, item: ItemProjection) {
		(self.core, self.item) = (core, item)
		// An Item that is nothing but a code has nothing else to share.
		hasCode = item.data.category == .authenticator
	}

	/// What nobody has copied is gone with the page.
	var uncopied: [CreatedLink] { links.filter { $0.url != nil && !$0.isCopied } }

	func readOpenLinks() async {
		guard case .succeeded(.itemShareLinks(_, _, _, let links)) =
			await core.request(.listItemShareLinks(accountId: item.accountId, itemId: item.itemId))
		else { return }
		open = links.filter { $0.status == .active }
	}

	func askAboutMail(_ serverUrl: String) async {
		// This Device already uses this address.
		guard case .succeeded(.serverSearched(.found(let sendsMail, _))) =
			await core.request(.findServer(address: serverUrl, insecureTransportConfirmed: true))
		else { return }
		self.sendsMail = sendsMail
		if !sendsMail { isForPeople = false }
	}

	func take() {
		let found = takeAddresses(in: written)
		let all = addresses + found.addresses.filter { !addresses.contains($0) }
		addresses = Array(all.prefix(Self.mostAddresses))
		let tooMany = Array(all.dropFirst(Self.mostAddresses))
		written = (found.rest + tooMany).joined(separator: ", ")
		addressProblem =
			!found.rest.isEmpty ? .formProblemEmail : !tooMany.isEmpty ? .shareTooMany(count: "\(Self.mostAddresses)") : nil
	}

	func remove(_ address: String) { addresses.removeAll { $0 == address } }

	func create() async {
		if isCreating { return }
		problem = nil
		if isForPeople {
			take()
			if addressProblem != nil { return }
			if addresses.isEmpty { return addressProblem = .formProblemEmail }
		}
		isCreating = true
		defer { isCreating = false }
		terms = Terms(validity: validity, isOnce: isOnce, isNamed: isNamed, hasCode: hasCode)
		made = isForPeople ? addresses.map { CreatedLink(email: $0) } : [CreatedLink(email: nil)]
		// They follow one by one. What stops one of them for a reason of its own does not stop the others.
		for index in made.indices where await make(index) {
			for left in made.indices.dropFirst(index + 1) { made[left].problem = made[index].problem }
			break
		}
		if links.isEmpty { (problem, made) = (made.first?.problem, []) }
	}

	/// Tries the one that did not work again.
	func retry(_ link: CreatedLink) async {
		guard let index = made.firstIndex(where: { $0.id == link.id }), !isCreating else { return }
		isCreating = true
		defer { isCreating = false }
		made[index].problem = nil
		_ = await make(index)
	}

	func noteCopied(_ ids: [String]) { for index in made.indices where ids.contains(made[index].id) { made[index].isCopied = true } }

	/// Answers whether the others would fail for the same reason.
	private func make(_ index: Int) async -> Bool {
		guard let terms else { return true }
		let email = made[index].email
		let draft = CreateShareDraft(
			accessMode: email == nil ? .anyone : .emailRestricted, allowedEmail: email, expiresIn: terms.validity,
			includeOneTimeSecret: terms.hasCode, isOneTimeUse: terms.isOnce, showSenderName: terms.isNamed)
		switch await core.request(.createShare(accountId: item.accountId, draft: draft, itemId: item.itemId)) {
		case .succeeded(.shareLinkCreated(_, _, let link)):
			(made[index].url, made[index].endsAt) = (link.shareUrl, moment(link.expiresAt))
			return false
		case .succeeded(.shareLinkRefused(let reason)):
			made[index].problem = reason == .readOnly ? .errorReadOnly : .mobileErrorGone
			return true
		case .succeeded:
			made[index].problem = .mobileErrorUnexpected
			return true
		case .failed(let error) where error.teamPageProblem?.code == .shareLinksDisabled:
			made[index].problem = .shareAdminDisabled
			return true
		case .failed(let error):
			// Core has asked three times by then. The Server may have made a link that nobody has now, and only its list knows.
			let isLost = [.connectionRequired, .outcomeUnknown].contains(error.code)
			made[index].problem = isLost ? .shareNeedsServer : error.code == .notApplied ? .shareChangeRefused : error.text
			return isLost || error.code == .notApplied || error.code == .rateLimited
		}
	}
}
