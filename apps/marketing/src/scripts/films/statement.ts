import { all, maybe, one, phoneQuery } from "../site";
import { bezier, type Film, GLIDE, LINEAR, type Role, SETTLE } from "./film";
import { splitWords } from "./headline";

// The big pause. "Bittery cloud" falls over letter by letter like dominoes and is gone, only its outline remains. In
// the same beat the line below becomes firm: where the data really lives.
const statement = (film: Film) => {
	const p = film.el;
	const phone = phoneQuery.matches;
	if (!("words" in p.dataset)) {
		splitWords(p);
		const w = all(".nowrap .word", p);
		for (const x of w) {
			x.innerHTML = `<span class="outline">${x.textContent}</span><span class="solid">${[...(x.textContent ?? "")].map((c) => `<i>${c}</i>`).join("")}</span>`;
		}
		for (const x of all(":scope > span .word", p)) {
			x.innerHTML = `${x.textContent}<i class="bright">${x.textContent}</i>`;
		}
	}
	const cloudWords = all(".word", p).filter(
		(x) => !x.closest(".statement p > span:not(.word)"),
	);
	const dataWords = all(":scope > span .word", p);
	const letters = all(".solid i", p);
	const outline = one(".outline", p);
	for (const [i, w] of cloudWords.entries())
		film
			.set(w, { z: phone ? 120 : 620, y: phone ? 30 : 60, rx: 30, o: 0 })
			.to(w, i * 0.07, i * 0.07 + 0.2, { o: 1 }, LINEAR)
			.to(
				w,
				i * 0.07,
				i * 0.07 + 1.1,
				{ z: 0, y: 0, rx: 0 },
				bezier(0.2, 0.3, 0.08, 1),
			);
	for (const [i, w] of dataWords.entries()) {
		const a = 0.35 + i * 0.045;
		film
			.set(w, { z: phone ? 100 : 460, y: phone ? 24 : 50, rx: 30, o: 0 })
			.to(w, a, a + 0.2, { o: 1 }, LINEAR)
			.to(w, a, a + 1, { z: 0, y: 0, rx: 0 }, bezier(0.2, 0.3, 0.08, 1));
	}
	// Time to read it first, then it falls.
	// The outline only appears where a letter has fallen.
	const TIP = 2.15;
	const STEP = 0.062;
	const FALL = bezier(0.55, 0, 0.9, 0.7);
	const outlineWidth = outline.offsetWidth;
	const ROOM = 20;
	film
		.set(outline, { o: 0, c: [-ROOM, outlineWidth, -ROOM, -ROOM, 0] })
		.cut(outline, TIP + 0.42, 1)
		.to(
			outline,
			TIP + 0.46,
			TIP + letters.length * STEP + 0.58,
			{ c: [-ROOM, -ROOM, -ROOM, -ROOM, 0] },
			LINEAR,
		);
	for (const [i, s] of letters.entries()) {
		const a = TIP + i * STEP;
		film
			.set(s, { rx: 0, rz: 0, o: 1 })
			.to(s, a, a + 0.16, { rx: 7 }, GLIDE)
			.to(s, a + 0.16, a + 0.56, { rx: -98 }, FALL)
			.cut(s, a + 0.55, 0);
	}
	const LIT = TIP + 0.5;
	for (const [i, w] of dataWords.entries()) {
		const h = one(".bright", w);
		const a = LIT + i * ((letters.length * STEP) / dataWords.length);
		film
			.set(h, { o: 0 })
			.to(h, a, a + 0.28, { o: 1 }, LINEAR)
			.to(w, a - 0.02, a + 0.1, { y: 5 }, GLIDE)
			.to(w, a + 0.1, a + 0.5, { y: 0 }, SETTLE);
	}
	film.duration = LIT + letters.length * STEP + 0.7;
};

export const roles: Role[] = [
	{
		name: "statement",
		el: maybe(".statement p"),
		build: statement,
		threshold: 0.35,
	},
];
