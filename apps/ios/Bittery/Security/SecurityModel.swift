import SwiftUI

/// What somebody should do about their passwords, as Core says it.
@MainActor @Observable
final class SecurityModel {
	/// Bittery has looked at every password. Until then nothing says that all of them are good.
	private(set) var report: PasswordReportProjection?
	private(set) var isTurning = false
	/// The passwords that Bittery made lately, as Core keeps them. A website may have one already that the Item has not.
	private(set) var made: [MadePassword] = []
	/// Only the last answer counts, and none after a Lock.
	private var asked = 0
	private let core: any CoreClient
	private let accountId: String
	private let messages: Messages

	init(core: any CoreClient, accountId: String, messages: Messages) {
		(self.core, self.accountId, self.messages) = (core, accountId, messages)
	}

	/// How many wait for somebody. It stands in the bar.
	var toDo: Int { report?.toChange ?? 0 }

	/// Every password has an answer. Only then the page may say that none is in a leak.
	var isLeakCheckComplete: Bool {
		guard let leaks = report?.leaks else { return false }
		return leaks.isOn && leaks.checkedAt != nil && leaks.unchecked == 0
	}

	func watch() async {
		await core.watch(.passwordReport(accountId: accountId)) {
			switch $0 {
			// A change makes it look again for a moment. What it said before stays that long.
			case .passwordReport(let report)?:
				if report.isRated { self.report = report }
				// Something changed, and with it maybe what waits.
				Task { await readMade() }
			default: (report, made, asked) = (nil, [], asked + 1)
			}
		}
	}

	func group(of itemId: String) -> PasswordGroup? {
		report?.groups.first { $0.passwords.contains { $0.item.itemId == itemId } }
	}

	/// The other Items with the password of this one.
	func others(like itemId: String) -> [ListedItem] {
		let all = (report?.groups ?? []).flatMap(\.passwords)
		guard let same = all.first(where: { $0.item.itemId == itemId })?.sameAs else { return [] }
		return all.filter { $0.sameAs == same && $0.item.itemId != itemId }.map(\.item)
	}

	/// The one whose former access concerns this Item.
	func whoSaw(_ itemId: String) -> FormerMember? {
		report?.formerMembers.first { $0.passwords.contains { $0.itemId == itemId } }
	}

	/// The new password that waits for this Item. Core ends that once the Item has another one than before.
	func taken(for itemId: String) -> String? { made.first { $0.waitsFor == itemId }?.password }

	func readMade() async {
		asked += 1
		let mine = asked
		let answer = await core.request(.readMadePasswords(accountId: accountId))
		if case .succeeded(.madePasswords(let passwords)) = answer, mine == asked { made = passwords }
	}

	/// Answers whether it is safe, also from a Lock.
	func take(_ password: String, along item: ItemProjection) async -> Bool {
		await note(password, address: item.data.value(of: .address), waitsFor: item.itemId)
	}

	/// The website did not want it. It stays among those that were made lately.
	func forget(_ itemId: String) async {
		if let password = taken(for: itemId) { _ = await note(password, address: nil, waitsFor: nil) }
	}

	private func note(_ password: String, address: String?, waitsFor itemId: String?) async -> Bool {
		let answer = await core.request(.noteMadePassword(accountId: accountId, address: address, password: password, waitsFor: itemId))
		if case .failed(let error) = answer {
			messages.problem(error.code.text)
			return false
		}
		await readMade()
		return true
	}

	func checkLeaks(_ isOn: Bool) async {
		if isTurning { return }
		isTurning = true
		defer { isTurning = false }
		if case .failed(let error) = await core.request(.setLeakCheck(accountId: accountId, isOn: isOn)) { messages.problem(error.code.text) }
	}
}

extension Protects {
	/// Why this password matters.
	var word: LocalizedStringResource {
		switch self {
		case .money: .protectsMoney
		case .home: .protectsHome
		case .server: .protectsServer
		case .domain: .protectsDomain
		case .accounts: .protectsAccounts
		case .code: .protectsCode
		case .person: .protectsPerson
		case .files: .protectsFiles
		}
	}
}

extension ReportedPassword {
	/// If Bittery does not know why it matters, it says how long the password is, and how old.
	func word(now: Date = .now) -> String {
		if let protects { return String(localized: protects.word) }
		let years = moment(since).map { Int((now.timeIntervalSince($0) / (365 * 86_400)).rounded()) } ?? 0
		let age: LocalizedStringResource =
			years < 1 ? .passwordSinceThisYear : years == 1 ? .passwordSinceOneYear : .passwordSinceYears(count: "\(years)")
		return "\(String(localized: .passwordLength(count: "\(length)"))), \(String(localized: age))"
	}
}
