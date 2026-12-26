// Docs: the search of the overview, and in a guide the contents that move along.
import { all, maybe, one, t } from "./site";

// Search over titles and headings, entirely in the browser.
interface Guide {
	title: string;
	summary: string;
	group: string;
	href: string;
	headings: [text: string, id: string][];
}
const query = maybe<HTMLInputElement>("#query");
if (query) {
	const form = query.form as HTMLFormElement;
	const guides: Guide[] = JSON.parse(one("#guides").textContent ?? "[]");
	const results = one("#results");
	const groups = one("#guide-groups");
	const UMLAUTS: Record<string, string> = {
		ä: "ae",
		ö: "oe",
		ü: "ue",
		ß: "ss",
	};
	const fold = (text: string) =>
		text
			.toLowerCase()
			.replace(/[äöüß]/g, (c) => UMLAUTS[c])
			.normalize("NFKD")
			.replace(/[\u0300-\u036f]/g, "");
	const ENTITIES: Record<string, string> = {
		"&": "&amp;",
		"<": "&lt;",
		">": "&gt;",
		'"': "&quot;",
	};
	const escapeHtml = (text: string) =>
		text.replace(/[&<>"]/g, (c) => ENTITIES[c]);

	/** Marks the words, also if somebody types "ae" for "ä". */
	const highlight = (text: string, words: string[]) => {
		const letters = [...text];
		const folded = letters.map(fold);
		const letterAt = folded.flatMap((f, i) => [...f].map(() => i));
		const whole = folded.join("");
		const marked = new Set<number>();
		for (const word of words) {
			const at = startOfWord(whole, word);
			if (at < 0) continue;
			for (let i = at; i < at + word.length; i++) marked.add(letterAt[i]);
		}
		return letters
			.map((c, i) =>
				marked.has(i) ? `<mark>${escapeHtml(c)}</mark>` : escapeHtml(c),
			)
			.join("")
			.replaceAll("</mark><mark>", "");
	};
	/** Where a word stands, at the start of a word if possible. */
	const startOfWord = (text: string, word: string) => {
		let at = text.indexOf(word);
		const first = at;
		while (at > 0 && /[a-z0-9]/.test(text[at - 1]))
			at = text.indexOf(word, at + 1);
		return at < 0 ? first : at;
	};
	const score = (text: string, words: string[]) => {
		const folded = fold(text);
		let sum = 0;
		for (const word of words) {
			const at = folded.indexOf(word);
			if (at < 0) return 0;
			if (at === 0) sum += 3;
			else sum += /[^a-z0-9]/.test(folded[at - 1]) ? 2 : 1;
		}
		return sum;
	};

	const search = () => {
		const text = query.value.trim();
		const words = fold(text).split(/\s+/).filter(Boolean);
		groups.hidden = words.length > 0;
		results.hidden = words.length === 0;
		if (!words.length) {
			results.innerHTML = "";
			return;
		}
		const hits: [score: number, label: string, place: string, href: string][] =
			[];
		for (const guide of guides) {
			const { title, summary, group, href } = guide;
			const own =
				score(title, words) * 3 || score(`${title} ${summary}`, words);
			if (own) hits.push([own + 10, title, group, href]);
			for (const [heading, id] of guide.headings) {
				const inside =
					score(heading, words) ||
					(score(`${title} ${heading}`, words) ? 0.5 : 0);
				if (inside) hits.push([inside, heading, title, `${href}#${id}`]);
			}
		}
		hits.sort((a, b) => b[0] - a[0]);
		const none = t(
			"No guides match “{query}”. Try a different word.",
			"Zu „{query}“ gibt es keine Anleitung. Versuch es mit einem anderen Wort.",
		).replace("{query}", () => escapeHtml(text));
		results.innerHTML = hits.length
			? `<ul>${hits
					.slice(0, 12)
					.map(
						([, label, place, href]) =>
							`<li><a href="${href}"><b>${highlight(label, words)}</b><span>${escapeHtml(place)}</span></a></li>`,
					)
					.join("")}</ul>`
			: `<p>${none}</p>`;
	};

	query.addEventListener("input", search);
	form.addEventListener("submit", (e) => {
		e.preventDefault();
		maybe("a", results)?.click();
	});
	window.addEventListener("keydown", (e) => {
		const active = document.activeElement as HTMLElement;
		if (e.key === "/" && !/^(INPUT|TEXTAREA)$/.test(active.tagName)) {
			e.preventDefault();
			query.focus();
			return;
		}
		if (active !== query && !results.contains(active)) return;
		if (e.key === "Escape") {
			query.value = "";
			search();
			query.focus();
			return;
		}
		const step = e.key === "ArrowDown" ? 1 : e.key === "ArrowUp" ? -1 : 0;
		const stops = [query, ...all("a", results)];
		if (!step || stops.length < 2) return;
		e.preventDefault();
		const next = stops.indexOf(active) + step + stops.length;
		stops[next % stops.length].focus();
	});
	const focusIfNamed = () => {
		if (location.hash === `#${form.id}`) query.focus();
	};
	focusIfNamed();
	window.addEventListener("hashchange", focusIfNamed);
	// After the jump the browser takes the focus away again.
	window.addEventListener("load", () => setTimeout(focusIfNamed));
	if (query.value) search();
}

// A guide: the contents show where somebody is reading.
const text = maybe("#text");
if (text) {
	const headings = all("h2[id]", text);
	const links = all<HTMLAnchorElement>(
		".guide-toc li a, .guide-menu nav:first-child li a",
	);
	const menu = one<HTMLDetailsElement>(".guide-menu");
	let current: HTMLElement | undefined;
	const follow = () => {
		const atEnd =
			innerHeight + scrollY >= document.documentElement.scrollHeight - 4;
		const line = atEnd ? innerHeight : 140;
		const heading =
			headings.findLast((h) => h.getBoundingClientRect().top < line) ??
			headings[0];
		if (!heading || heading === current) return;
		current = heading;
		for (const link of links) {
			if (link.hash === `#${heading.id}`)
				link.setAttribute("aria-current", "true");
			else link.removeAttribute("aria-current");
		}
	};
	window.addEventListener("scroll", follow, { passive: true });
	window.addEventListener("resize", follow);
	follow();

	document.addEventListener("click", (e) => {
		const target = e.target as Element;
		if (!menu.contains(target) || target.closest(".guide-menu-inner a"))
			menu.open = false;
	});
	window.addEventListener("keydown", (e) => {
		if (e.key !== "Escape" || !menu.open) return;
		menu.open = false;
		one("summary", menu).focus();
	});
	maybe(".guide-nav [aria-current]")?.scrollIntoView({ block: "nearest" });
	if (!location.hash) scrollTo(0, 0);
}
