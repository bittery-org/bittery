import { all, maybe, one, phoneQuery, t } from "../site";
import {
	type Box,
	bezier,
	DRIFT,
	type Film,
	GLIDE,
	LINEAR,
	type Role,
	ruler,
	SETTLE,
	SLIDE,
	VANISH,
} from "./film";

// Measure as if the card lay flat, without its own tilt.
const measureFlat = <T>(
	el: HTMLElement,
	work: (box: (el: Element) => Box) => T,
) => {
	const tilted = all("*", el);
	for (let e: HTMLElement | null = el; e; e = e.parentElement) tilted.push(e);
	const before = tilted.map(({ style }) => {
		const { transform, rotate } = style;
		if (transform || rotate) {
			style.transform = "none";
			style.rotate = "none";
		}
		return { style, transform, rotate };
	});
	const measure = ruler();
	const origin = measure(el);
	const result = work((e) => {
		const box = measure(e);
		return {
			x: box.left - origin.left,
			y: box.top - origin.top,
			w: box.width,
			h: box.height,
		};
	});
	for (const { style, transform, rotate } of before) {
		style.transform = transform;
		style.rotate = rotate;
	}
	return result;
};

/** The pointers of the larger films, once more. */
const borrow = (el: HTMLElement, name: string): HTMLElement => {
	const own = maybe(`:scope > .${name}`, el);
	if (own) return own;
	const copy = one(`.encryption .${name}, .opening-stage .${name}`).cloneNode(
		true,
	) as HTMLElement;
	copy.removeAttribute("style");
	for (const child of all("[style]", copy)) child.removeAttribute("style");
	el.append(copy);
	return copy;
};

// The Emergency Kit: a sheet, folded twice like a letter. Flat paper, only the back is a shade darker.
const kit = (film: Film) => {
	const el = film.el;
	const sheet = one(".kitp:not(.folded .kitp)", el);
	let folded = maybe(".folded", el);
	if (!folded) {
		folded = document.createElement("div");
		folded.className = "folded";
		folded.setAttribute("aria-hidden", "true");
		for (let i = 0; i < 3; i++) {
			const d = document.createElement("div");
			const v = document.createElement("div");
			const r = document.createElement("i");
			d.className = "third";
			v.className = "front";
			r.className = "rear";
			v.append(sheet.cloneNode(true));
			d.append(v, r);
			folded.append(d);
		}
		sheet.after(folded);
	}
	const h = Math.round(sheet.offsetHeight / 3);
	const b = sheet.offsetWidth;
	const thirds = all(".third", folded);
	folded.style.width = `${b}px`;
	folded.style.height = `${3 * h}px`;
	for (const [i, d] of thirds.entries()) {
		d.style.top = `${i * h}px`;
		d.style.height = `${h}px`;
		const k = one(".kitp", d);
		k.style.top = `${-i * h}px`;
		k.style.width = `${b}px`;
		k.style.height = `${3 * h}px`;
	}
	const zu = bezier(0.5, 0, 0.18, 1);
	const lying = { y: -h * (phoneQuery.matches ? 0.78 : 0.12), rz: -5, s: 0.95 };
	film.set(folded, lying).to(folded, 0.1, 1.15, { y: 0, rz: 0, s: 1 }, SLIDE);
	film
		.set(thirds[0], { rx: -177, z: 2 })
		.to(thirds[0], 0.35, 1.2, { rx: 0, z: 0 }, zu)
		.set(thirds[1], { rx: 0 })
		.set(thirds[2], { rx: 178.5, z: 1 })
		.to(thirds[2], 0.85, 1.6, { rx: -7, z: 0 }, zu)
		.to(thirds[2], 1.6, 1.95, { rx: 0 }, GLIDE);
	film.loopFrom = 0;
	film.rest = 2;
	const Z = 2.02;
	film
		.to(thirds[2], Z, Z + 0.75, { rx: 178.5, z: 1 }, zu)
		.to(thirds[0], Z + 0.4, Z + 1.15, { rx: -177, z: 2 }, zu)
		.to(folded, Z + 0.3, Z + 1.2, lying, GLIDE);
	film.duration = Z + 1.35;
};

// The secret address: the stranger's pointer returns. The secret part hides from it letter by letter, and the door
// stays closed.
const address = (film: Film) => {
	const el = film.el;
	const phone = phoneQuery.matches;
	const b = one(".mono b", el);
	if (!maybe(".slot", b)) {
		const T = b.textContent ?? "";
		b.setAttribute("aria-label", T);
		b.innerHTML = T.split(/(?<=-)/)
			.map(
				(s) =>
					`<span class="chunk">${[...s].map((c) => `<span class="slot"><i>${c}</i><i>${c === "-" ? "-" : "•"}</i></span>`).join("")}</span>`,
			)
			.join("<wbr>");
	}
	const Z = all(".slot", b);
	const thief = borrow(el, "thief");
	const check = maybe<SVGElement>(".res svg", el);
	const boxes = measureFlat(el, (o) => ({
		b: o(b),
		z: Z.map(o),
		el: o(el),
		adr: o(one(".adr", el)),
	}));
	const W = boxes.el.w;
	const A = 0.9;
	const COVER = A + 0.25;
	const target = [
		boxes.b.x + boxes.b.w * (phone ? 0.55 : 0.32),
		boxes.b.y + boxes.b.h * 0.7,
	];
	film
		.set(thief, { x: W + 40, y: boxes.el.h + 30, o: 0 })
		.to(thief, 0.15, 0.3, { o: 1 }, LINEAR)
		.to(thief, 0.15, A, { x: target[0], y: target[1] }, GLIDE);
	Z.forEach((z, i) => {
		const [k, p] = all("i", z);
		const d =
			Math.hypot(boxes.z[i].x - target[0], boxes.z[i].y - target[1]) / 260;
		const a = COVER - 0.12 + d * 0.38;
		const r = 3.9 + i * 0.022;
		if (k.textContent === "-") return;
		film
			.set(k, { yp: 0 })
			.set(p, { yp: 100 })
			.to(k, a, a + 0.3, { yp: -100 })
			.to(p, a, a + 0.42, { yp: 0 }, SETTLE)
			.to(k, r, r + 0.42, { yp: 0 }, SETTLE)
			.to(p, r, r + 0.3, { yp: 100 });
	});
	for (const k of [COVER + 0.55, COVER + 0.95])
		film
			.to(thief, k - 0.07, k, { s: 0.86 }, LINEAR)
			.to(thief, k + 0.03, k + 0.28, { s: 1 }, SETTLE);
	film
		.to(
			thief,
			COVER + 0.5,
			COVER + 1,
			{ x: target[0] + (phone ? 40 : 120) },
			DRIFT,
		)
		.to(
			thief,
			COVER + 1.4,
			COVER + 2.1,
			{ x: W + 60, y: boxes.el.h * 0.2 },
			VANISH,
		)
		.to(thief, COVER + 1.9, COVER + 2.1, { o: 0 }, LINEAR);
	if (check)
		film
			.set(check, { s: 1 })
			.to(check, COVER + 0.95, COVER + 1.08, { s: 1.35 }, GLIDE)
			.to(check, COVER + 1.08, COVER + 1.5, { s: 1 }, SETTLE);
	film.loopFrom = 0;
	film.rest = 4.9;
	film.duration = 5;
};

// Data leaks: a password is changed, its row leaves the list, and the heading counts along.
const leaks = (film: Film) => {
	const el = film.el;
	const S = all(".excerpt", el).find((x) => x.offsetWidth);
	if (!S) {
		film.duration = film.rest = 0;
		return;
	}
	const title = one("h1", S);
	const lead = one(".lead", S);
	const headings = all("h2.group", S);
	const lists = all("ul.sheet", S);
	const hot = one(".hot", lists[0]);
	const action = one(".side", lists[0]);
	const pointer = borrow(S, phoneQuery.matches ? "finger" : "pointer");
	if (!maybe(".double", title))
		title.innerHTML = `<span class="double"><span>${t("You should change 2 passwords", "2 Passwörter solltest du ändern")}</span><span aria-hidden="true">${t("You should change one password", "Ein Passwort solltest du ändern")}</span></span>`;
	const line = hot.parentElement as HTMLElement;
	if (!maybe(".good", line))
		hot.insertAdjacentHTML(
			"afterend",
			`<span class="good" aria-hidden="true"><svg class="i"><use href="#i-check"/></svg>${t("Changed", "Geändert")}</span>`,
		);
	const done = one(".good", line);
	const [before, after] = all(".double > span", title);
	const boxes = measureFlat(S, (o) => ({
		h: o(title),
		G: headings.map(o),
		l: o(action),
		r: o(lists[0]),
	}));
	const shift = boxes.G[1].y - boxes.G[0].y;
	const camera = 1.75;
	const LEAVE = camera + 0.75;
	const REST = LEAVE + 3;
	for (const [i, x] of [title, lead].entries())
		film
			.set(x, { y: 14 + i * 6, z: 0 })
			.to(x, 0.05 + i * 0.05, 0.75 + i * 0.05, { y: 0 });
	const below = [headings[1], ...lists.slice(1)];
	for (const [i, x] of [headings[0], lists[0], ...below].entries())
		film
			.set(x, { x: 0, y: 26 + i * 10, z: 70 - i * 12, rx: -16, o: 1 })
			.to(x, 0.08 + i * 0.06, 0.95 + i * 0.06, { y: 0, z: 0, rx: 0 }, SLIDE);
	const [mx, my] = [boxes.l.x + boxes.l.w * 0.5, boxes.l.y + boxes.l.h * 0.6];
	film
		.set(pointer, { x: mx - 60, y: my + 150, o: 0, z: 40 })
		.to(pointer, camera - 0.85, camera - 0.65, { o: 1 }, LINEAR)
		.to(pointer, camera - 0.85, camera - 0.12, { x: mx, y: my }, GLIDE)
		.to(pointer, camera - 0.07, camera, { s: 0.86 }, LINEAR)
		.to(pointer, camera + 0.03, camera + 0.3, { s: 1 }, SETTLE)
		.to(pointer, camera + 0.5, camera + 0.8, { o: 0 }, LINEAR);
	film
		.set(hot, { o: 1, y: 0 })
		.to(hot, camera + 0.02, camera + 0.16, { o: 0, y: -8 }, LINEAR)
		.set(done, { o: 0, y: 10 })
		.to(done, camera + 0.08, camera + 0.3, { o: 1, y: 0 });
	film
		.to(lists[0], camera + 0.1, camera + 0.6, { z: 60 }, GLIDE)
		.to(lists[0], LEAVE, LEAVE + 0.5, { x: 120, z: 160, o: 0 }, VANISH)
		.to(headings[0], LEAVE, LEAVE + 0.25, { o: 0 }, LINEAR);
	for (const [i, x] of below.entries())
		film.to(
			x,
			LEAVE + 0.22 + i * 0.04,
			LEAVE + 0.9 + i * 0.04,
			{ y: -shift },
			SLIDE,
		);
	film
		.set(before, { yp: 0 })
		.set(after, { yp: 110 })
		.to(before, LEAVE + 0.3, LEAVE + 0.75, { yp: -110 })
		.to(after, LEAVE + 0.3, LEAVE + 0.85, { yp: 0 }, SETTLE);
	film.loopFrom = 1;
	film.rest = REST;
	film
		.to(before, REST + 0.02, REST + 0.4, { yp: 0 })
		.to(after, REST + 0.02, REST + 0.3, { yp: 110 });
	for (const [_i, x] of below.entries())
		film.to(x, REST + 0.02, REST + 0.6, { y: 0 }, SLIDE);
	film
		.to(lists[0], REST + 0.2, REST + 0.2, { x: 0, z: 0 })
		.to(lists[0], REST + 0.35, REST + 0.65, { o: 1 }, LINEAR)
		.to(headings[0], REST + 0.35, REST + 0.65, { o: 1 }, LINEAR)
		.to(hot, REST + 0.2, REST + 0.2, { o: 1, y: 0 })
		.to(done, REST + 0.2, REST + 0.2, { o: 0, y: 10 });
	film.duration = REST + 0.8;
};

export const roles: Role[] = [
	{
		name: "kit",
		el: maybe(".card-kit .picture"),
		build: kit,
		queue: "recovery",
		headStart: 99,
		threshold: 0.2,
		replayAt: 0.5,
		pause: 10000,
	},
	{
		name: "address",
		el: maybe("#address"),
		build: address,
		queue: "recovery",
		threshold: 0.6,
		pause: 8000,
	},
	{
		name: "leaks",
		el: maybe(".card-leaks .picture"),
		build: leaks,
		queue: "recovery",
		headStart: 1.05,
		threshold: 0.4,
		pause: 7000,
	},
];
