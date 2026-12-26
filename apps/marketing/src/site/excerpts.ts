import german from "../excerpts/de.json";
import type { Lang } from "./language";

// Pictures of the app are pieces of its HTML, so they stay sharp, follow the theme and can move. They are written in
// English. `de.json` has the German texts, and a piece that is built differently in German has a file of its own.

const FILES = import.meta.glob<string>("../excerpts/*.html", {
	query: "?raw",
	import: "default",
	eager: true,
});
const GERMAN: Record<string, string> = german;

const decode = (html: string) =>
	html
		.replaceAll("&nbsp;", " ")
		.replaceAll("&lt;", "<")
		.replaceAll("&gt;", ">")
		.replaceAll("&quot;", '"')
		.replaceAll("&amp;", "&");
const encode = (text: string) =>
	text.replaceAll("&", "&amp;").replaceAll("<", "&lt;").replaceAll(">", "&gt;");

/** The letters that somebody searches for stay marked, wherever they stand in the German word. */
const mark = (text: string, marked: string) => {
	const at = text.toLowerCase().indexOf(marked.toLowerCase());
	if (at < 0) return encode(text);
	const end = at + marked.length;
	return `${encode(text.slice(0, at))}<mark>${encode(text.slice(at, end))}</mark>${encode(text.slice(end))}`;
};
const TAG_OR_TEXT = /<(?!\/?mark\b)[^>]+>|(?:[^<]|<\/?mark\b[^>]*>)+/g;
const READ_ALOUD = /( (?:aria-label|placeholder|title|alt|data-w)=")([^"]*)"/g;
const toGerman = (html: string) =>
	html.replace(TAG_OR_TEXT, (piece) => {
		if (piece.startsWith("<") && !piece.startsWith("<mark"))
			return piece.replace(READ_ALOUD, (whole, start, text) => {
				const translated = GERMAN[decode(text)];
				return translated ? `${start}${encode(translated)}"` : whole;
			});
		const [, before, text, after] = /^(\s*)([\s\S]*?)(\s*)$/.exec(piece) ?? [];
		const plain = decode(text.replace(/<\/?mark\b[^>]*>/g, ""));
		const translated = GERMAN[plain.replace(/\s+/g, " ")];
		if (!translated) return piece;
		const marked = /<mark\b[^>]*>([^<]*)/.exec(text)?.[1];
		return (
			before + (marked ? mark(translated, marked) : encode(translated)) + after
		);
	});

const read = (name: string, lang: Lang): string => {
	const own = FILES[`../excerpts/${name}.de.html`];
	if (lang === "de" && own) return own.trim();
	const html = FILES[`../excerpts/${name}.html`];
	if (!html) throw new Error(`There is no picture ${name}`);
	return lang === "de" ? toGerman(html.trim()) : html.trim();
};

const DRAWERS = [
	[
		"private",
		"petrol",
		"user-round",
		"Private",
		"Privat",
		"only you",
		"nur du",
	],
	["family", "orange", "heart", "Family", "Familie", "3 people", "3 Personen"],
	["team", "blue", "users", "Team", "Team", "3 people", "3 Personen"],
	[
		"accounting",
		"gold",
		"piggy-bank",
		"Accounting",
		"Buchhaltung",
		"3 people",
		"3 Personen",
	],
	["server", "green", "terminal", "Server", "Server", "2 people", "2 Personen"],
];
/** The vaults behind the search, as file drawers. */
const drawers = (lang: Lang) =>
	DRAWERS.map(([vault, color, icon, en, de, peopleEn, peopleDe]) => {
		const [name, people] = lang === "de" ? [de, peopleDe] : [en, peopleEn];
		const head = `<span class="vm" style="--v:var(--v-${color})"><svg class="i"><use href="#i-${icon}"></use></svg></span><b>${name}</b><small>${people}</small>`;
		return `<div class="drawer" data-vault="${name}"><div class="drawer-head">${head}</div>${read(`vault-${vault}`, lang)}</div>`;
	}).join("");

/** The app in the opening film: its layers lie on top of each other. The second lap brings the other five. */
const opening = (size: string, lang: Lang) => {
	const layers = Array.from({ length: 10 }, (_, i) =>
		read(`opening-${size}-${i}`, lang),
	);
	return read(`opening-${size}`, lang).replace(
		"<!-- layers -->",
		() =>
			`${layers.slice(0, 5).join("")}<template>${layers.slice(5).join("")}</template>`,
	);
};
const search = (lang: Lang) =>
	read("search", lang).replace(
		"<!-- layers -->",
		() => read("search-st", lang) + read("search-co", lang),
	);

const COMPOSED: Record<string, (lang: Lang) => string> = {
	"opening-desktop": (lang) => opening("desktop", lang),
	"opening-tablet": (lang) => opening("tablet", lang),
	"opening-phone": (lang) => opening("phone", lang),
	search,
	drawers,
};

/** The content of an element that shows a piece of the app. */
export const excerpt = (name: string, lang: Lang) => ({
	dangerouslySetInnerHTML: {
		__html: COMPOSED[name]?.(lang) ?? read(name, lang),
	},
});
