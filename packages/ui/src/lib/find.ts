/*
 * How Bittery finds things: several words in any order, each the beginning of a word. "müller word"
 * and "mueller word" both find "WordPress, Müller GmbH".
 */

const oneOfEach: Record<string, string> = {
	ø: "o",
	ł: "l",
	đ: "d",
	ı: "i",
	ς: "σ",
};

/**
 * In Hindi or Thai a mark can be a vowel, which belongs to the word. Hebrew and Arabic are mostly
 * written without theirs.
 */
const LEFT_OUT = /(?!\p{Alphabetic})\p{M}|(?=[\u0590-\u06ff])\p{M}/gu;

/** Chinese, Japanese, Thai, Lao, Burmese and Khmer have no spaces between words. */
const NO_SPACES =
	/[\u0e00-\u0eff\u1000-\u109f\u1780-\u17ff\u3040-\u30ff\u3400-\u9fff\u{20000}-\u{3ffff}]/u;

const NO_WORD = /[^\p{Alphabetic}\p{N}]+/u;

/** Small letters without their dots, accents and strokes. Core does the same in `found_text.rs`. */
export const plain = (text: string): string =>
	text
		.toLowerCase()
		.normalize("NFKD")
		.replace(LEFT_OUT, "")
		.replace(/[øłđıς]/g, (letter) => oneOfEach[letter] ?? letter);

/** Without spaces a word can begin at every sign. */
export const wordsIn = (plain: string): string[] =>
	plain
		.split(NO_WORD)
		.filter(Boolean)
		.flatMap((word) => {
			if (!NO_SPACES.test(word)) return [word];
			const signs = [...word];
			return signs.flatMap((sign, at) =>
				at === 0 || NO_SPACES.test(sign) ? [signs.slice(at).join("")] : [],
			);
		});

/** Whether somebody has typed so much that it may also stand inside a longer text. */
export const isEnough = (part: string): boolean =>
	part.length > 2 || NO_SPACES.test(part);

/** Whether a word begins at this place. */
export const isBegin = (plain: string, at: number): boolean =>
	at === 0 ||
	NO_SPACES.test(plain.charAt(at)) ||
	NO_WORD.test(plain.charAt(at - 1));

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
	const words = wordsIn(plain(small));
	if (other !== small) words.push(...wordsIn(plain(other)));
	return words;
}

export const queryWords = (query: string): string[] =>
	plain(query).split(/\s+/).filter(Boolean).map(withoutAddress);

/** Of an address from the browser only the website counts: "https://www.shop.example/login" is "shop.example". */
function withoutAddress(word: string): string {
	const rest = word.replace(/^https?:\/\//, "");
	const host = rest.split(/[/?#]/, 1)[0] ?? "";
	const isAddress =
		rest !== word ||
		(host !== rest && host.includes(".")) ||
		/^www\./.test(word);
	if (!isAddress) return word;
	return host.replace(/^.*@|:\d*$/g, "").replace(/^www\./, "") || word;
}

/** Whether every word of the query begins a word of the text, or stands in it from three letters on. */
export function fits(text: string, query: string): boolean {
	const words = wordsOf(text);
	const whole = plain(text);
	return queryWords(query).every(
		(part) =>
			words.some((word) => word.startsWith(part)) ||
			(isEnough(part) && whole.includes(part)),
	);
}

interface Piece {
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
		if (isBegin(text, at)) return at;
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
