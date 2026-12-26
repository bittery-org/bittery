import { isEmail } from "../outside/email";

/** Each gets a link of its own, and the Server makes 50 a day for one person. */
export const MOST_ADDRESSES = 20;

export interface TakenAddresses {
	/** In small letters, each once. */
	addresses: string[];
	/** What is no address, as it was written. */
	rest: string[];
}

/**
 * Takes the addresses out of what somebody has written or pasted: separated by commas, spaces or lines,
 * and also like mail programs write them, "Lisa Ohm <lisa@example.org>".
 */
export function takeAddresses(text: string): TakenAddresses {
	const addresses = new Set<string>();
	const rest: string[] = [];
	// In quotes before a bracket stands a name. Where semicolons separate people, a comma belongs to it too.
	const people = text
		.replace(/"[^"]*"(?=\s*<)/g, " ")
		.split(text.includes(";") ? /[;\n\t]/ : /[,\n\t]/);
	/** Takes the addresses out of these words, and answers with the others. */
	const others = (words: readonly string[]) =>
		words.filter((word) => {
			const address = word.replace(/^"?(mailto:)?|"$/gi, "").toLowerCase();
			const isAddress = isEmail(address);
			if (isAddress) addresses.add(address);
			return !isAddress;
		});
	const wordsOf = (part: string) => part.split(/[\s,]+/).filter(Boolean);
	for (const person of people) {
		const left: string[] = [];
		let end = 0;
		for (const found of person.matchAll(/<([^<>]*)>/g)) {
			const [bracket, inside = ""] = found;
			// The name of whoever is in the bracket. An address that is not right yet is none.
			const name = others(wordsOf(person.slice(end, found.index)));
			end = found.index + bracket.length;
			if (inside.trim())
				left.push(
					...name.filter((word) => word.includes("@")),
					...others([inside.trim()]),
				);
			else left.push(...name, bracket);
		}
		left.push(...others(wordsOf(person.slice(end))));
		if (left.length > 0) rest.push(left.join(" "));
	}
	return { addresses: [...addresses], rest };
}

export const joinAddresses = (
	before: readonly string[],
	more: readonly string[],
): string[] => [...new Set([...before, ...more])];
