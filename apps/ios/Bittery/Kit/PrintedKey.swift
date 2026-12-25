import Foundation

/// The two keys of the Emergency Kit, as they are printed. Core says whether one is right.
struct PrintedKey: Equatable, Sendable {
	let prefix: String
	private let groups: [Int]

	static let secret = PrintedKey(prefix: "A3-", groups: [2, 6, 6, 5, 5, 5])
	static let recovery = PrintedKey(prefix: "R1-", groups: [2, 6, 6, 5, 5, 5, 5, 5])

	/// How many letters and digits are not there yet.
	func missing(in key: String) -> Int { groups.reduce(0, +) - key.count(where: Self.isSign) }

	/// Finds a typing error before anything is sent: only these signs are ever printed.
	func hasOnlyItsSigns(_ key: String) -> Bool {
		key.dropFirst(prefix.count).allSatisfy { ("A"..."Z").contains($0) || ("2"..."7").contains($0) || $0 == "-" }
	}

	/// Letters and digits in the groups that are printed on the kit.
	func grouped(_ raw: String) -> String {
		var rest = withBeginning(raw)[...]
		var parts: [Substring] = []
		for size in groups where !rest.isEmpty {
			parts.append(rest.prefix(size))
			rest = rest.dropFirst(size)
		}
		return parts.joined(separator: "-")
	}

	/// While somebody writes. A change in the middle leaves the groups alone, or the caret would jump to the end.
	func grouped(_ typed: String, after before: String) -> String {
		let isAtEnd = typed.hasPrefix(before) || before.hasPrefix(typed) || typed.last != before.last
		return isAtEnd ? grouped(typed) : typed
	}

	/// Whoever sees "A3-" standing there already types only what follows. A key of another kind keeps its own
	/// beginning, so that the page can say which one it is: no key has a 1 anywhere else.
	private func withBeginning(_ raw: String) -> String {
		let signs = raw.uppercased().filter(Self.isSign)
		let beginning = String(prefix.dropLast())
		let isAnother = signs.dropFirst().first == "1" || raw.prefixMatch(of: /\s*[A-Za-z][0-9]-/) != nil
		// One sign alone does not tell yet.
		return signs.count < 2 || signs.hasPrefix(beginning) || isAnother ? signs : beginning + signs
	}

	static func isSign(_ sign: Character) -> Bool { sign.isASCII && (sign.isLetter || sign.isNumber) }
}
