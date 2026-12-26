import { all, phoneQuery } from "../site";
import { bezier, type Film, LINEAR } from "./film";

// Headlines come from the same space as the app: every word floats above the tilted plane and settles like a row. After
// a good second everything can be read. Screen readers get the whole sentence.
/** Puts every word into a span of its own. */
export const splitWords = (el: HTMLElement) => {
	if ("words" in el.dataset) return;
	el.dataset.words = "";
	const sentence = (el.textContent ?? "").replace(/\s+/g, " ").trim();
	el.setAttribute("aria-label", sentence);
	const walk = (parent: Node) => {
		for (const node of [...parent.childNodes]) {
			if (!(node instanceof Text)) {
				walk(node);
				continue;
			}
			const pieces = node.data.split(/(\s+)/).filter(Boolean);
			node.replaceWith(
				...pieces.map((piece) => {
					if (!piece.trim()) return " ";
					const word = document.createElement("span");
					word.className = "word";
					word.textContent = piece;
					word.setAttribute("aria-hidden", "true");
					return word;
				}),
			);
		}
	};
	walk(el);
};

export const headline = (film: Film) => {
	splitWords(film.el);
	film.el.classList.add("moving");
	const words = all(".word", film.el);
	const isTitle = film.el.localName === "h1";
	const fromLeft = (film.index ?? 0) % 2 === 0;
	let y = null;
	let line = -1;
	for (const w of words) {
		w.style.transform = "";
	}
	for (const [i, w] of words.entries()) {
		if (w.offsetTop !== y) {
			y = w.offsetTop;
			line++;
		}
		const a = (isTitle ? 0.02 : 0) + i * 0.035 + line * 0.09;
		const phone = phoneQuery.matches;
		const lift = (phone ? 110 : isTitle ? 330 : 240) - line * (phone ? 20 : 40);
		film
			.set(w, {
				x: (fromLeft ? -1 : 1) * (phone ? 10 : 46),
				y: phone ? -16 : isTitle ? 74 : 44,
				z: lift,
				rx: 46,
				rz: (fromLeft ? -1 : 1) * (phone ? 9 : 13),
				o: 0,
			})
			.to(w, a, a + 0.16, { o: 1 }, LINEAR)
			.to(
				w,
				a,
				a + (isTitle ? 0.98 : 0.86),
				{ x: 0, y: 0, z: 0, rx: 0, rz: 0 },
				bezier(0.3, 0.1, 0.08, 1),
			);
	}
};
