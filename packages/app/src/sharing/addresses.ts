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
	// In quotes stands only a name. Where semicolons separate people, a comma belongs to a name as well.
	const people = text
		.replace(/"[^"]*"/g, " ")
		.split(text.includes(";") ? /[;\n\t]/ : /[,\n\t]/);
	for (const person of people) {
		const [, inBrackets] = /<([^<>]*)>/.exec(person) ?? [];
		const words = inBrackets
			? [inBrackets.trim()]
			: person.split(/[\s,]+/).filter(Boolean);
		const others: string[] = [];
		for (const word of words) {
			const address = word.replace(/^mailto:/i, "").toLowerCase();
			if (isEmail(address)) addresses.add(address);
			else others.push(word);
		}
		if (others.length > 0) rest.push(others.join(" "));
	}
	return { addresses: [...addresses], rest };
}

export const joinAddresses = (
	before: readonly string[],
	more: readonly string[],
): string[] => [...new Set([...before, ...more])];
