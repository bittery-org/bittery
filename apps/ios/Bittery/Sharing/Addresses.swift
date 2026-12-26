import Foundation

/// Takes the addresses out of what somebody has written or pasted: separated by commas, spaces or lines, and
/// also like mail programs write them, "Lisa Ohm <lisa@example.org>".
func takeAddresses(in text: String) -> (addresses: [String], rest: [String]) {
	var (found, rest): ([String], [String]) = ([], [])
	// In quotes before a bracket stands a name. Where semicolons separate people, a comma belongs to it too.
	let plain = text.replacing(/"[^"]*"(?=\s*<)/, with: " ")
	/// Takes the addresses out of these words, and answers with the others.
	func others(_ words: [String]) -> [String] {
		words.filter { word in
			let address = word.replacing(/^"?(?:mailto:)?/.ignoresCase(), with: "").replacing(/"$/, with: "").lowercased()
			if !isEmail(address) { return true }
			if !found.contains(address) { found.append(address) }
			return false
		}
	}
	func words(_ part: Substring) -> [String] { part.split(whereSeparator: { $0.isWhitespace || $0 == "," }).map(String.init) }
	for person in plain.split(whereSeparator: { "\n\t".contains($0) || $0 == (text.contains(";") ? ";" : ",") }) {
		var (left, end): ([String], String.Index) = ([], person.startIndex)
		for bracket in person.matches(of: /<([^<>]*)>/) {
			// The name of whoever is in the bracket. An address that is not right yet is none.
			let name = others(words(person[end..<bracket.range.lowerBound]))
			let inside = bracket.output.1.trimmingCharacters(in: .whitespaces)
			left += inside.isEmpty ? name + [String(bracket.output.0)] : name.filter { $0.contains("@") } + others([inside])
			end = bracket.range.upperBound
		}
		left += others(words(person[end...]))
		if !left.isEmpty { rest.append(left.joined(separator: " ")) }
	}
	return (found, rest)
}
