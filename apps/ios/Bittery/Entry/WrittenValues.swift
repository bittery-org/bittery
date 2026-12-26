import Foundation

/// "4242 4242 4242 4242", in the groups that stand on the card. It works on a number that is not finished, too.
func shownCardNumber(_ text: String) -> String {
	let digits = String(text.filter { $0.isASCII && $0.isNumber }.prefix(19))
	let sizes = digits.hasPrefix("34") || digits.hasPrefix("37") ? [4, 6, 5] : digits.count == 14 && digits.hasPrefix("3") ? [4, 6, 4] : [4, 4, 4, 4, 3]
	var rest = digits[...]
	return sizes.compactMap { size in
		defer { rest = rest.dropFirst(size) }
		return rest.isEmpty ? nil : String(rest.prefix(size))
	}
	.joined(separator: " ")
}

/// What is stored, as somebody writes it here. Whatever else an import brought along is shown as it is: a line
/// that looks empty, or lacks a digit, would change the Item once the form is saved.
enum Stored {
	static func cardNumber(_ stored: String) -> String {
		let shown = shownCardNumber(stored)
		return shown.filter { $0 != " " } == stored.filter { !$0.isWhitespace && $0 != "-" } ? shown : stored
	}

	/// Only this century is written with two digits.
	static func expiryDate(_ stored: String) -> String {
		let text = stored.filter { !$0.isWhitespace }
		guard let match = text.wholeMatch(of: /(\d{1,2})\/(?:20)?(\d{2})/) ?? text.wholeMatch(of: /(\d{2})(?:20)?(\d{2})/) else { return stored }
		return "\(match.output.1.count == 1 ? "0" : "")\(match.output.1) / \(match.output.2)"
	}
}

/// "08 / 29". The line comes by itself, and goes again with the digit in front of it.
func shownExpiry(_ text: String, after before: String) -> String {
	let digits = String(text.filter { $0.isASCII && $0.isNumber }.prefix(4))
	let isDeleting = text.count < before.count
	return digits.count > 2 || (digits.count == 2 && !isDeleting) ? "\(digits.prefix(2)) / \(digits.dropFirst(2))" : digits
}

/// "netflix.com" for "https://netflix.com/".
func shortWebsite(_ url: String?) -> String? {
	guard let match = url?.wholeMatch(of: /https:\/\/([^\/]+)\/?/) else { return url }
	return String(match.output.1)
}

extension OpenedItem {
	/// Where its website is, if it has one that a browser opens. A server at home has a port, and often no encryption.
	var page: URL? {
		guard listed.website != nil, case .login(let login) = content.data, let url = login.url?.trimmingCharacters(in: .whitespaces) else { return nil }
		// Nobody types the beginning, and without one it is encrypted.
		return URL(string: url.prefixMatch(of: /https?:\/\//.ignoresCase()) == nil ? "https://\(url)" : url)
	}
}

/// A date as people write it in the language of the app. Core knows it as "1984-05-14".
enum Birthday {
	private static var isGerman: Bool { WordLanguage.ofApp == .de }
	private static var sign: String { isGerman ? "." : "/" }

	/// Whatever an import brought along stays as it is.
	static func shown(_ stored: String) -> String {
		guard let match = stored.wholeMatch(of: /(\d{4})-(\d{2})-(\d{2})/) else { return stored }
		let (_, year, month, day) = match.output
		return (isGerman ? [day, month, year] : [month, day, year]).joined(separator: sign)
	}

	/// Core says whether there is such a day.
	static func stored(_ written: String) -> String {
		guard let match = written.trimmingCharacters(in: .whitespaces).wholeMatch(of: /(\d{2})\D(\d{2})\D(\d{4})/) else { return written }
		let (_, one, two, year) = match.output
		return isGerman ? "\(year)-\(two)-\(one)" : "\(year)-\(one)-\(two)"
	}

	/// Puts the signs in while somebody writes. Whoever writes "1." means the first.
	static func grouped(_ text: String, after before: String) -> String {
		let padded = text.replacing(/(^|\D)(\d)(\D)/) { "\($0.output.1)0\($0.output.2)\($0.output.3)" }
		let digits = String(padded.filter { $0.isASCII && $0.isNumber }.prefix(8))
		let parts = [digits.prefix(2), digits.dropFirst(2).prefix(2), digits.dropFirst(4)].filter { !$0.isEmpty }
		let isAtSign = (digits.count == 2 || digits.count == 4) && text.count >= before.count
		return parts.joined(separator: sign) + (isAtSign ? sign : "")
	}
}
