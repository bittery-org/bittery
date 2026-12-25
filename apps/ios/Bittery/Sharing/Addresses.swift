import Foundation

/// Takes the addresses out of what somebody has written or pasted: separated by commas, spaces or lines, and
/// also like mail programs write them, "Lisa Ohm <lisa@example.org>".
func takeAddresses(in text: String) -> (addresses: [String], rest: [String]) {
	var (found, rest): ([String], [String]) = ([], [])
	// In quotes stands only a name. Where semicolons separate people, a comma belongs to a name as well.
	let plain = text.replacing(/"[^"]*"/, with: " ")
	for person in plain.split(whereSeparator: { "\n\t".contains($0) || $0 == (text.contains(";") ? ";" : ",") }) {
		let inBrackets = person.firstMatch(of: /<([^<>]*)>/).map { [$0.output.1.trimmingCharacters(in: .whitespaces)] }
		let words = inBrackets ?? person.split(whereSeparator: { $0.isWhitespace || $0 == "," }).map(String.init)
		var others: [String] = []
		for word in words {
			let address = word.replacing(/^mailto:/.ignoresCase(), with: "").lowercased()
			if address.wholeMatch(of: /[^\s@]+@[^\s@]+\.[^\s@.]+/) == nil { others.append(word) }
			else if !found.contains(address) { found.append(address) }
		}
		if !others.isEmpty { rest.append(others.joined(separator: " ")) }
	}
	return (found, rest)
}
