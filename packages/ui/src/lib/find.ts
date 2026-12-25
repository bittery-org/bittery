/*
 * How Bittery finds things: several words in any order, each the beginning of a word. "müller word"
 * and "mueller word" both find "WordPress, Müller GmbH".
 */

const withoutStroke: Record<string, string> = { ø: "o", ł: "l", đ: "d" };

/** Small letters without their dots, accents and strokes. */
export const plain = (text: string): string =>
	text
		.toLowerCase()
		.normalize("NFKD")
		.replace(/[\u0300-\u036f]/g, "")
		.replace(/[øłđ]/g, (letter) => withoutStroke[letter] ?? letter);

const spelledOut: Record<string, string> = {
	ä: "ae",
	ö: "oe",
	ü: "ue",
	ß: "ss",
};

/** The words of a text, also in the spelling without umlauts. */
export function wordsOf(text: string): string[] {
	const small = text.toLowerCase();
	const other = small.replace(/[äöüß]/g, (letter) => spelledOut[letter] ?? "");
	const words = plain(small).split(/[^a-z0-9]+/);
	if (other !== small) words.push(...plain(other).split(/[^a-z0-9]+/));
	return words.filter(Boolean);
}

export const queryWords = (query: string): string[] =>
	plain(query).split(/\s+/).filter(Boolean);

/** Whether every word of the query begins a word of the text, or stands in it from three letters on. */
export function fits(text: string, query: string): boolean {
	const words = wordsOf(text);
	const whole = plain(text);
	return queryWords(query).every(
		(part) =>
			words.some((word) => word.startsWith(part)) ||
			(part.length > 2 && whole.includes(part)),
	);
}

export interface Piece {
	text: string;
	isFound: boolean;
}

/** The text in pieces, so that the letters somebody typed can be bright. */
export function foundPieces(text: string, query: string): Piece[] {
	const small = plain(text);
	const words = queryWords(query);
	// A letter that became two would put every mark in the wrong place.
	if (words.length === 0 || small.length !== text.length)
		return [{ text, isFound: false }];
	const found = new Set<number>();
	for (const word of words) {
		const start = startOf(small, word);
		for (let at = start; start >= 0 && at < start + word.length; at++)
			found.add(at);
	}
	const pieces: Piece[] = [];
	for (let at = 0; at < text.length; at++) {
		const last = pieces.at(-1);
		const isFound = found.has(at);
		if (last?.isFound === isFound) last.text += text[at];
		else pieces.push({ text: text[at] ?? "", isFound });
	}
	return pieces;
}

/** Better at the beginning of a word than in the middle of one. */
function startOf(text: string, word: string): number {
	for (let at = text.indexOf(word); at >= 0; at = text.indexOf(word, at + 1))
		if (at === 0 || !/[a-z0-9]/.test(text[at - 1] ?? "")) return at;
	return text.indexOf(word);
}

/** How many letters two words are apart. */
export function lettersApart(a: string, b: string): number {
	let row = Array.from({ length: b.length + 1 }, (_, index) => index);
	for (let i = 1; i <= a.length; i++) {
		const next = [i];
		for (let j = 1; j <= b.length; j++)
			next[j] = Math.min(
				(row[j] ?? 0) + 1,
				(next[j - 1] ?? 0) + 1,
				(row[j - 1] ?? 0) + (a[i - 1] === b[j - 1] ? 0 : 1),
			);
		row = next;
	}
	return row[b.length] ?? 0;
}
