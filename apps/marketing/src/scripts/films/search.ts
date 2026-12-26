import { all, maybe, one, phoneQuery } from "../site";
import {
	addCamera,
	bezier,
	childOf,
	DRIFT,
	type Film,
	GLIDE,
	LINEAR,
	measureIn,
	type Role,
	SETTLE,
	SLIDE,
	textWidth,
	VANISH,
	withoutMotion,
} from "./film";

// Five vaults stand behind each other like file drawers. Two letters, and the hits pull themselves out of their vault
// to the front.
const search = (film: Film) => {
	const el = film.el;
	const phone = phoneQuery.matches;
	const width = el.clientWidth;
	const height = el.clientHeight;
	const frame = one(".film-window", el);
	const app = one(".search-app", el);
	const layer = all(".layer", app)[film.lap];
	const bar = one(".searchline", app);
	const field = one(".field", bar);
	const input = one<HTMLInputElement>("input", bar);
	const clear = one(".end", bar);
	const typed = ["st", "co"][film.lap];
	const drawers = all(".drawer", el);
	for (const l of all(".layer", app)) l.classList.toggle("gone", l !== layer);
	const hl = one(".hl", layer);
	hl.style.transform = "";
	const boxes = withoutMotion(el, () => {
		const o = measureIn(frame, width);
		return {
			app: o(app),
			field: o(field),
			drawer: o(drawers[0]),
			head: o(one(".drawer-head", drawers[0])),
			rows: all(".row", layer).map((r) => ({
				r,
				o: o(r),
				v: one(".pv .mid", r).textContent?.trim(),
			})),
			list: o(hl.offsetParent ?? layer),
		};
	});
	const scale = boxes.app.w / app.offsetWidth;
	const camera = addCamera(film, one(".world", el), {
		x: width / 2,
		y: height / 2,
	});
	const hits = boxes.rows.filter((x) => x.o.y + x.o.h < height - 4);
	const stepY = (boxes.head.h / scale) * 0.86;
	const stepZ = phone ? 44 : 62;
	for (const x of boxes.rows)
		x.r.classList.toggle("clipped", !hits.includes(x));
	// The highlight lies exactly on the first row, at every width.
	if (hits[0]) {
		hl.style.top = `${(hits[0].o.y - boxes.list.y) / scale}px`;
		hl.style.height = `${hits[0].o.h / scale}px`;
	}

	// A. The vaults rise, the last one first.
	const FOCUS = 1.15;
	const KEY1 = FOCUS + 0.4;
	const KEY2 = KEY1 + 0.3;
	const RISE = KEY2 + 0.18;
	film.loopFrom = FOCUS - 0.15;
	const standing = (i: number) => ({
		x: 0,
		y: -i * stepY,
		z: -i * stepZ,
		rx: 0,
		o: 1,
	});
	for (const [i, x] of drawers.entries()) {
		const a = (drawers.length - 1 - i) * 0.07;
		film
			.set(x, {
				x: 0,
				y: 150 - i * stepY * 0.4,
				z: -i * stepZ * 2.2 + 60,
				rx: -38,
				o: 1,
			})
			.to(x, a, a + 0.95, standing(i), bezier(0.25, 0.4, 0.12, 1));
	}
	film.set(bar, { z: 150, y: -10 }).to(bar, 0.05, 1, { z: 24, y: 0 }, SLIDE);

	// B. Two letters.
	const caret = childOf(field, "i", "text-caret");
	const textLeft =
		input.offsetLeft + Number.parseFloat(getComputedStyle(input).paddingLeft);
	caret.style.left = `${textLeft}px`;
	caret.style.top = "50%";
	const RETURN = RISE + 5.4;
	const HOME = RETURN + 0.95;
	film
		.steps(
			(v) => {
				input.value = v;
			},
			[0, ""],
			[KEY1, typed[0]],
			[KEY2, typed],
			[RETURN, ""],
		)
		.steps(
			(v) => input.classList.toggle("zf", v),
			[0, false],
			[FOCUS, true],
			[RETURN + 0.3, false],
		);
	film
		.set(clear, { o: 0 })
		.cut(clear, KEY1, 1)
		.cut(clear, RETURN, 0)
		.set(caret, { o: 0, x: 0 })
		.cut(caret, FOCUS, 1)
		.to(caret, KEY1, KEY1, { x: textWidth(typed[0], input) + 1 })
		.to(caret, KEY2, KEY2, { x: textWidth(typed, input) + 1 })
		.cut(caret, RISE + 0.9, 0);

	// C. Every hit rises from behind its vault and finds its place. Then the vaults sink away.
	const taken = new Map();
	for (const [j, x] of hits.entries()) {
		const i = drawers.findIndex((c) => c.dataset.vault === x.v);
		const k = taken.get(i) ?? 0;
		taken.set(i, k + 1);
		const s = (boxes.drawer.w / x.o.w) * 0.94;
		const x0 =
			(boxes.drawer.x + boxes.drawer.w / 2 - x.o.x - x.o.w / 2) / scale;
		const y0 = (boxes.drawer.y - x.o.y) / scale - i * stepY;
		const rowHeight = x.o.h / scale;
		const a = RISE + j * 0.055;
		const p = childOf(x.r, "i", "plate");
		x.r.dataset.part = "";
		const inside = { x: x0, y: y0 + 4, z: -i * stepZ - 12, s, rx: 0 };
		const above = {
			x: x0 + (k ? 26 : -8),
			y: y0 - rowHeight * (0.92 + k * 0.5),
			z: -i * stepZ - 12 - k * 6,
			s,
		};
		film
			.set(x.r, { ...inside, o: 0 })
			.cut(x.r, a, 1)
			.to(x.r, a, a + 0.36, above, bezier(0.3, 0.6, 0.3, 1))
			.to(
				x.r,
				a + 0.3,
				a + 0.62,
				{ z: (phone ? 54 : 150) - j * (phone ? 4 : 8), rx: -14 },
				GLIDE,
			)
			.to(x.r, a + 0.3, a + 1.08, { x: 0, y: 0, s: 1 }, SLIDE)
			.to(x.r, a + 0.6, a + 1.12, { z: 0, rx: 0 }, SLIDE)
			.set(p, { o: 1 })
			.to(p, a + 0.95, a + 1.2, { o: 0 }, LINEAR);
		const vaultMark = one(".pv .vm", x.r);
		film
			.set(vaultMark, { s: 1 })
			.to(vaultMark, a + 1.1, a + 1.24, { s: 1.5 }, GLIDE)
			.to(vaultMark, a + 1.24, a + 1.6, { s: 1 }, SETTLE);
		// Back into the vault.
		const b = RETURN + (hits.length - 1 - j) * 0.03;
		film
			.to(p, b, b + 0.08, { o: 1 }, LINEAR)
			.to(x.r, b, b + 0.5, above, GLIDE)
			.to(x.r, b + 0.42, b + 0.66, inside, VANISH)
			.cut(x.r, b + 0.66, 0);
	}
	for (const [i, x] of drawers.entries()) {
		const a = RISE + 0.42 + i * 0.05;
		const b = RETURN + 0.02 + (drawers.length - 1 - i) * 0.03;
		film
			.to(
				x,
				a,
				a + 0.62,
				{ y: 250 - i * stepY * 0.2, z: -120 - i * stepZ, rx: -58 },
				bezier(0.6, 0, 0.7, 0.8),
			)
			.to(x, a + 0.34, a + 0.6, { o: 0 }, LINEAR)
			.to(x, b, b + 0.1, { o: 1 }, LINEAR)
			.to(x, b, b + 0.62, standing(i), bezier(0.25, 0.4, 0.12, 1));
	}
	for (const x of all(".group, .hl, .keys", layer))
		film
			.set(x, { o: 0 })
			.to(x, RISE + 1.05, RISE + 1.35, { o: 1 }, LINEAR)
			.to(x, RETURN, RETURN + 0.12, { o: 0 }, LINEAR);

	// The camera: from above onto the drawers, then sideways along the colors of the vaults.
	const zoom = phone ? 1.12 : 1.2;
	const leftX = width * 0.42;
	camera.move(0.7, KEY1 + 0.1, {
		py: height * 0.44,
		m: 1.03,
		rx: phone ? -9 : -11,
	});
	camera.move(
		RISE - 0.05,
		RISE + 1.2,
		{ py: height * 0.5, m: 1, rx: 5 },
		SLIDE,
	);
	camera.move(RISE + 1.15, RISE + 2.2, {
		px: leftX,
		py: height * 0.4,
		m: zoom,
		rx: 8,
		ry: phone ? 11 : 17,
		rz: phone ? -1.4 : -2,
	});
	camera.move(
		RISE + 2.2,
		RISE + 3.7,
		{
			px: leftX,
			py: height * 0.58,
			m: zoom * 1.02,
			rx: 5,
			ry: phone ? 7 : 11,
			rz: -1,
		},
		DRIFT,
	);
	camera.move(RISE + 3.7, RISE + 4.9, {});
	camera.move(RETURN, HOME, { py: height * 0.44, m: 1.01, rx: -6 }, GLIDE);
	film.rest = RETURN - 0.05;
	film.duration = HOME + 0.15;
};

export const roles: Role[] = [
	{
		name: "search",
		el: maybe("#search-stage"),
		build: search,
		threshold: 0.35,
		laps: 2,
		leans: () => ({ max: 5, over: 380, follows: 1.2 }),
	},
];
