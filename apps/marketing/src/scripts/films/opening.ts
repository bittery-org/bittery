import { all, maybe, one, phoneQuery, t } from "../site";
import {
	addCamera,
	type Box,
	type Curve,
	childOf,
	DRIFT,
	type Film,
	GLIDE,
	GROW,
	LAND,
	LINEAR,
	measureIn,
	type Role,
	SETTLE,
	SWING,
	sharpen,
	textWidth,
	VANISH,
	type View,
	withoutMotion,
} from "./film";
import { headline } from "./headline";

// Two laps: Wolkenkiste first, then GitHub. Whatever was used last stands at the top of the list afterwards,
// as in the app.
const ROUNDS = [
	{
		typed: ["w", "wo"],
		name: "Wolkenkiste|lena@brandt.example",
		codes: ["918401", "704962"],
		layers: [0, 1, 2, 3, 4, 5],
		turn: 1,
	},
	{
		typed: ["g", "gi"],
		name: "GitHub|lena-brandt",
		codes: ["969892", "335207"],
		layers: [5, 6, 7, 8, 9, 0],
		turn: -1,
	},
];
const opening = (film: Film) => {
	const el = film.el;
	// The app at this width. The other two are hidden.
	const view = all(".excerpt", el).find((x) => x.offsetWidth) ?? el;
	const app = one(".i-app", view);
	const frame = one(".film-window", el);
	const phone = phoneQuery.matches;
	const tight = !phone && innerWidth < 1101;
	const width = el.clientWidth;
	const height = el.clientHeight;
	const ROUND = ROUNDS[film.lap];
	const CODES = ROUND.codes;
	const template = maybe<HTMLTemplateElement>("template", app);
	template?.replaceWith(template.content);
	for (const l of all(".layer", app))
		l.classList.toggle(
			"gone",
			!ROUND.layers.some((i) => l.classList.contains(`layer-${i}`)),
		);
	const layers = ROUND.layers.map((i) => one(`.layer-${i}`, app));
	const bar = one(".searchline", app);
	const field = one(".field", bar);
	const input = one<HTMLInputElement>("input", bar);
	const open = one(".row.open", layers[3]);
	const openLast = one(".row.open", layers[4]);
	for (const o of [open, openLast]) {
		childOf(o, "i", "half upper");
		childOf(o, "i", "half lower");
	}
	for (const l of layers.slice(1, 4))
		for (const h of all(".hl", l)) {
			h.dataset.y ??=
				/translateY\(([\d.]+)px/.exec(h.style.transform)?.[1] ?? "42";
			h.style.top = `${h.dataset.y}px`;
			h.style.transform = "";
		}
	if (!maybe(".code b", open))
		for (const [k, o] of [open, openLast].entries()) {
			const c = one(".code", o);
			c.innerHTML = [0, 3]
				.map(
					(a) =>
						`<span>${[...CODES[k].slice(a, a + 3)].map((z, i) => `<b>${k ? z : `<i>${z}</i><i>${CODES[1][a + i]}</i>`}</b>`).join("")}</span>`,
				)
				.join("");
		}
	for (const x of all(".clipped", app)) x.classList.remove("clipped");
	for (const x of all(".paper", app)) childOf(x, "i", "backing");
	// The camera comes closest here.
	for (const x of [one(".code", open), one(".left", open)]) sharpen(x, 3);
	if (!phone)
		for (const x of all(
			".sg .do .cp, .sg .val > :not(.code, .left, [data-shell])",
			open,
		))
			sharpen(x, 2);

	const boxes = withoutMotion(el, () => {
		const o = measureIn(frame, width);
		for (const l of layers) {
			l.style.visibility = "visible";
		}
		if (phone)
			for (const x of [open, openLast]) {
				x.style.position = "absolute";
				const s = o(x.parentElement as HTMLElement);
				x.style.inset = "auto";
				x.style.left = `${-s.x}px`;
				x.style.top = `${-s.y}px`;
				x.style.width = `${width}px`;
				x.style.height = `${height}px`;
			}
		else
			for (const { style } of [open, openLast]) {
				style.position = "";
				style.inset = "";
				style.width = "";
				style.height = "";
			}
		const rows = (l: HTMLElement) =>
			all(".row:has(.nm)", l)
				.filter((r) => r.offsetWidth)
				.map((r) => {
					const text = (selector: string) =>
						maybe(selector, r)?.textContent?.trim() ?? "";
					return { r, n: `${text(".nm")}|${text(".ac")}`, o: o(r) };
				});
		const m = {
			lists: layers.map(rows),
			field: o(field),
			open: o(open),
			openLast: o(openLast),
			o: new Map<Element, Box>(),
		};
		for (const l of layers)
			for (const x of all(
				".sheet, .row, .us, .vt, .hl, .group, h2, .logo, .nm, .sg, .do .cp, .code, .dots, .left, .hero, .tools",
				l,
			))
				if (x.offsetWidth) m.o.set(x, o(x));
		for (const x of all(".leftcol, .leftcol *, .shelf, .shelf *", app))
			if (x.offsetWidth) m.o.set(x, o(x));
		for (const l of layers) {
			l.style.visibility = "";
		}
		return m;
	});
	const lists = boxes.lists;
	const cardBox = boxes.open;
	/** Undefined for what this width does not show. */
	const measured = (x: Element | null) => (x ? boxes.o.get(x) : undefined);
	const boxOf = (x: Element) => boxes.o.get(x) as Box;
	const bottom = height - (phone ? 0 : 14);
	// What would stick out of the window at the bottom does not appear. So the window needs no clipping, and every
	// part keeps its depth.
	for (const l of layers) {
		for (const x of all(".row, .cust h2, .group", l)) {
			// The open item stays, however low the window is. Without this its logo and name would be missing.
			if (x === open || x === openLast) continue;
			const r = measured(x);
			if (r && r.y + r.h > bottom) x.classList.add("clipped");
		}
		for (const x of all(".sheet", l)) {
			const shown = all(".row:not(.clipped)", x);
			const b = maybe(".backing", x);
			const s = measured(shown.at(-1) ?? null);
			const k = measured(x);
			x.classList.toggle("empty", !shown.length);
			if (b && s && k)
				b.style.bottom = `${Math.max(0, k.y + k.h - s.y - s.h)}px`;
		}
	}
	for (const s of all(".leftcol *, .shelf *", app)) {
		const r = measured(s);
		if (r && (r.y > bottom - 34 || (r.y + r.h > bottom - 6 && r.h < 64)))
			s.classList.add("clipped");
	}
	const shown = (x: HTMLElement | null): x is HTMLElement =>
		Boolean(x?.offsetWidth) && !x?.classList.contains("clipped");
	const visible = Math.max(
		phone ? 330 : 420,
		Math.min(height, innerHeight - (el.getBoundingClientRect().top + scrollY)),
	);
	const camera = addCamera(film, one(".world", el), {
		x: width / 2,
		y: visible / 2,
	});

	// A. Assembly: the parts float above the lying window and settle from back to front.
	const SETTLED = 2.15;
	const start = 0.62;
	film
		.set(
			frame,
			phone
				? { rx: 40, rz: -34, s: 0.8, x: 12, y: -10, z: 0, o: 0 }
				: { rx: 42, rz: -38, s: 0.76, x: 50, y: 50, z: 0, o: 0 },
		)
		.to(frame, 0, 0.3, { o: 1 }, LINEAR)
		.to(frame, 0, start + 0.5, { rz: phone ? -29 : -31 }, DRIFT)
		.to(frame, start, SETTLED, { rx: 0, rz: 0, s: 1, x: 0, y: 0, z: 0 }, SWING);
	const parts = [
		...all(".leftcol > *", app),
		...all(".shelf section", app),
		...all(".backing, .tabs, .sortline, .cust h2, .row", layers[0]),
		maybe(".bar", app),
		bar,
		maybe(".dock", app),
	].filter(shown);
	const rows = parts.filter((x) => x.matches(".row, h2"));
	parts.forEach((x, n) => {
		const k = rows.indexOf(x);
		const isSheet = x.matches(".backing");
		const star = x === lists[0].find((y) => y.n.startsWith("Wolkenkiste"))?.r;
		const z = isSheet
			? 16
			: star
				? phone
					? 190
					: 250
				: k >= 0
					? 40 + (rows.length - 1 - k) * (phone ? 14 : 13)
					: x.matches(".bar")
						? 190
						: x.matches(".searchline")
							? phone
								? 190
								: 235
							: x.matches(".dock")
								? 120
								: x.matches(".shelf section")
									? 210 - n * 34
									: 130 - n * 40;
		const a =
			start +
			0.08 +
			(star
				? 0.42
				: k >= 0
					? (rows.length - 1 - k) * 0.025
					: x.matches(".searchline")
						? 0.3
						: 0.04);
		const v = 0.02 + n * 0.018;
		x.dataset.part = "";
		film
			.set(x, { z, o: 0 })
			.to(x, v, v + 0.22, { o: 1 }, LINEAR)
			.to(x, v, v + 0.7, { z: z * 1.12 }, LAND)
			.to(x, a, a + 1.05, { z: 0 }, SWING);
		if (isSheet) return;
		const p = childOf(x, "i", "plate");
		const u = boxOf(x);
		if (u && x.closest(".leftcol, .shelf"))
			p.style.bottom = `${Math.max(-4, u.y + u.h - bottom + 8)}px`;
		film.set(p, { o: 1 }).to(p, a + 0.72, a + 1.08, { o: 0 }, LINEAR);
	});

	// B. Search: ⌘K and two letters.
	const FOCUS = SETTLED + 0.25;
	const KEY1 = FOCUS + 1.0;
	const KEY2 = KEY1 + 0.5;
	const OPEN = KEY2 + 0.95;
	const COPY = OPEN + 2.35;
	const CODE = COPY + 1.95;
	const BACK = CODE + 0.95;
	const CLOSE = BACK + 1.75;
	film.loopFrom = FOCUS;
	const caret = childOf(field, "i", "text-caret");
	const textLeft =
		input.offsetLeft + Number.parseFloat(getComputedStyle(input).paddingLeft);
	caret.style.left = `${textLeft}px`;
	caret.style.top = "50%";
	film
		.steps(
			(v) => {
				input.value = v;
			},
			[0, ""],
			[KEY1, ROUND.typed[0]],
			[KEY2, ROUND.typed[1]],
			[BACK, ""],
		)
		.steps(
			(v) => input.classList.toggle("zf", v),
			[0, false],
			[FOCUS + 0.6, true],
			[OPEN + 0.1, false],
		);
	const [clear, shortcut] = [
		one(".end.double", bar),
		one(".end:not(.double)", bar),
	];
	film
		.cut(clear, KEY1, 1)
		.cut(shortcut, KEY1, 0)
		.cut(clear, BACK, 0)
		.cut(shortcut, BACK, 1);
	film
		.set(caret, { o: 0, x: 0 })
		.cut(caret, FOCUS + 0.6, 1)
		.to(caret, KEY1, KEY1, { x: textWidth(ROUND.typed[0], input) + 1 })
		.to(caret, KEY2, KEY2, { x: textWidth(ROUND.typed[1], input) + 1 })
		.cut(caret, OPEN, 0);
	const everything = maybe(".leftcol [aria-current]", app);
	if (everything)
		film.steps(
			(v) => everything.setAttribute("aria-current", v),
			[0, "true"],
			[KEY1, "false"],
			[BACK, "true"],
		);
	film
		.to(shortcut, FOCUS + 0.42, FOCUS + 0.52, { s: 0.86 }, LINEAR)
		.to(shortcut, FOCUS + 0.52, FOCUS + 0.8, { s: 1 }, SETTLE);

	// From one layer to the next: what stays moves, what does not fit sinks away, what is new rises from the depth.
	const MOVABLE =
		".backing, .tabs, .sortline, .cust h2, h2.group, .hl, .row, .found > *:not(ul, .hl, h2)";
	type Row = (typeof lists)[number][number];
	const change = (
		a: number,
		from: number,
		to: number,
		d: number,
		{
			card,
			steady,
			closing,
		}: {
			/** The row grows into the open item. */
			card?: boolean;
			/** Nothing floats or waits for its turn. */
			steady?: boolean;
			/** The open item shrinks into this row. */
			closing?: Row;
		} = {},
	) => {
		const staying = new Map<string, Row>();
		const same = new Set<Element>();
		for (const x of lists[to]) {
			const y = lists[from].find((z) => z.n === x.n && shown(z.r));
			if (y && shown(x.r)) staying.set(x.n, y);
		}
		const headings = (l: number) => all(".group", layers[l]).filter(shown);
		for (const x of headings(from)) {
			const y = headings(to).find((z) => z.textContent === x.textContent);
			if (y) {
				same.add(x);
				same.add(y);
			}
		}
		{
			const [x, y] = [from, to].map((l) => maybe(".hl", layers[l]));
			const a = measured(x);
			const b = measured(y);
			if (
				x &&
				y &&
				a &&
				b &&
				Math.abs(a.y - b.y) < 2 &&
				Math.abs(a.h - b.h) < 2
			) {
				same.add(x);
				same.add(y);
			}
		}
		const old = all(MOVABLE, layers[from]).filter(shown);
		const fresh = all(MOVABLE, layers[to]).filter(shown);
		const brief = (k: HTMLElement) => k.matches(".group, h2, .sortline, .keys");
		let i = 0;
		let j = 0;
		let along: number | null = null;
		for (const x of old) {
			if (x === open || x === openLast) continue;
			x.dataset.part = "";
			film.set(x, { o: 1, z: 0 });
			const e = lists[from].find((z) => z.r === x);
			if (card && x === row.r) {
				for (const y of [one(".logo", x), one(".nm", x)]) film.cut(y, a, 0);
				for (const y of all(".us, .vt, .cp", x))
					film.set(y, { o: 1 }).to(y, a, a + 0.16, { o: 0 }, LINEAR);
				film.to(x, a, a + GROW_TIME, { z: lift + 4 }, GROW).cut(x, a + 0.3, 0);
			} else if (
				(e && staying.has(e.n)) ||
				same.has(x) ||
				(card && x.matches(".hl"))
			)
				film.cut(x, a, 0);
			else if (x.matches(".backing") && closing)
				film
					.to(x, a, a, { z: -3 })
					.to(x, a + d * 0.8, a + d + 0.15, { o: 0 }, LINEAR);
			else if (x.matches(".backing"))
				film.to(x, a, a + 0.3, { z: -280, o: 0 }, VANISH);
			else if (brief(x)) film.to(x, a, a + 0.1, { o: 0 }, LINEAR);
			else {
				const v = i++ * 0.02;
				film.to(x, a + v, a + v + 0.32, { z: -240, o: 0 }, VANISH);
			}
		}
		for (const x of fresh) {
			if (x === open || x === openLast) continue;
			x.dataset.part = "";
			if (to) film.set(x, { o: 0 });
			const e = lists[to].find((z) => z.r === x);
			const y = e && staying.get(e.n);
			if (closing && x === closing.r) {
				film.to(x, a, a, { o: 0, y: 0, z: 0 }).cut(x, a + d - 0.01, 1);
				for (const y of all(".us, .vt, .cp", x))
					film
						.set(y, { o: 1 })
						.to(y, a, a, { o: 0 })
						.to(y, a + d - 0.01, a + d + 0.2, { o: 1 }, LINEAR);
			} else if (e && y) {
				const dy = y.o.y - e.o.y;
				along = dy;
				const v = steady ? 0 : j++ * 0.05;
				film
					.to(x, a, a, { o: 1, y: dy, z: 0 })
					.to(x, a + v, a + v + d, { y: 0 }, steady ? GROW : GLIDE);
				if (!steady && Math.abs(dy) > 2) {
					const p = childOf(x, "i", "plate");
					film
						.to(x, a + v, a + v + d * 0.4, { z: 12 }, LAND)
						.to(x, a + v + d * 0.45, a + v + d, { z: 0 }, GLIDE)
						.set(p, { o: 0 })
						.to(p, a, a + 0.05, { o: 1 }, LINEAR)
						.to(p, a + v + d * 0.72, a + v + d, { o: 0 }, LINEAR);
				}
				for (const s of [".us", ".vt"]) {
					const n = maybe(s, x);
					const newBox = measured(n);
					const oldBox = measured(maybe(s, y.r));
					if (newBox && oldBox) {
						const dx = oldBox.x - y.o.x - (newBox.x - e.o.x);
						if (Math.abs(dx) > 1)
							film
								.set(n, { x: 0 })
								.to(n, a, a, { x: dx })
								.to(n, a + v, a + v + d, { x: 0 }, steady ? GROW : GLIDE);
					}
				}
			} else if (x.matches(".backing"))
				film
					.to(x, a, a, { o: 0, z: 0 })
					.to(
						x,
						a + (closing ? d * 0.6 : 0.05),
						a + (closing ? d : 0.4),
						{ o: 1 },
						LINEAR,
					);
			else if (same.has(x)) film.cut(x, a, 1);
			else if (brief(x))
				film
					.to(x, a, a, { o: 0, y: 7, z: 0 })
					.to(
						x,
						a + (closing ? d * 0.8 : 0.13),
						a + (closing ? d + 0.2 : 0.5),
						{ o: 1, y: 0 },
					);
			else if (x.matches(".hl"))
				film.to(x, a + 0.22, a + 0.42, { o: 1 }, LINEAR);
			else {
				const v = (steady ? 0.25 : 0.12) + j++ * (to === 4 ? 0.035 : 0.05);
				const isAlong = steady && along !== null;
				film
					.to(x, a, a, {
						o: 0,
						y: !steady ? 60 : (along ?? 26),
						z: steady ? 0 : -200,
					})
					.to(
						x,
						isAlong ? a : a + v,
						isAlong ? a + d : a + v + d + 0.1,
						{ y: 0, z: 0 },
						isAlong ? GROW : LAND,
					)
					.to(x, a + v, a + v + 0.24, { o: 1 }, LINEAR);
			}
		}
	};
	const row = lists[2].find((x) => x.n === ROUND.name) ?? lists[2][0];
	const GROW_TIME = 0.72;
	const lift = phone ? 2 : 36;
	film.set(openLast, { o: 0 });
	change(KEY1, 0, 1, 0.62);
	change(KEY2, 1, 2, 0.5);

	// C. Open: the row grows into a card and comes forward.
	const [upper, lower] = [one(".half.upper", open), one(".half.lower", open)];
	// The card covers the headings.
	change(OPEN, 2, 3, GROW_TIME, { card: true, steady: true });
	for (const x of all(".group", layers[3]).filter(shown))
		film.to(x, OPEN, OPEN + 0.2, { o: 0 }, LINEAR);
	open.dataset.part = "";
	film
		.set(open, { o: 0, z: 0, y: 0 })
		.cut(open, OPEN, 1)
		.to(
			open,
			OPEN,
			OPEN + GROW_TIME * (phone ? 0.45 : 1),
			{ z: phone ? 46 : lift },
			GROW,
		);
	if (phone)
		film.to(
			open,
			OPEN + GROW_TIME * 0.45,
			OPEN + GROW_TIME + 0.1,
			{ z: lift },
			GLIDE,
		);
	const room = 140;
	const fromY = row.o.y - cardBox.y;
	// Shadows may reach over the edge, and the cut lies in the lower half.
	const SEAM = 56;
	const upperCut = [-room, -room, SEAM, -room, 0];
	const lowerCut = (h: number) => [59 - h, -room, -room, -room, 0];
	film
		.set(upper, {
			y: fromY,
			c: [-room, -room, cardBox.h - row.o.h / 2, -room, 0],
		})
		.to(upper, OPEN, OPEN + GROW_TIME, { y: 0, c: upperCut }, GROW)
		.set(upper, { sx: row.o.w / cardBox.w })
		.set(lower, { sx: row.o.w / cardBox.w })
		.to(upper, OPEN, OPEN + GROW_TIME, { sx: 1 }, GROW)
		.to(lower, OPEN, OPEN + GROW_TIME, { sx: 1 }, GROW)
		.set(lower, { y: fromY + row.o.h - cardBox.h, c: lowerCut(row.o.h / 2) })
		.to(lower, OPEN, OPEN + GROW_TIME, { y: 0, c: lowerCut(SEAM) }, GROW);
	for (const s of [".logo", ".nm"]) {
		const n = one(s, open);
		const v = one(s, row.r);
		const a = boxOf(n);
		const b = boxOf(v);
		n.style.transformOrigin = "0 50%";
		const k =
			s === ".logo"
				? b.w / a.w
				: Number.parseFloat(getComputedStyle(v).fontSize) /
					Number.parseFloat(getComputedStyle(n).fontSize);
		film
			.set(n, { x: b.x - a.x, y: b.y + b.h / 2 - a.y - a.h / 2, s: k })
			.to(n, OPEN, OPEN + GROW_TIME, { x: 0, y: 0, s: 1 }, GROW);
	}
	for (const [i, x] of [one(".sub", open), one(".tools", open)].entries())
		film
			.set(x, { o: 0, y: fromY - 6 })
			.to(x, OPEN, OPEN + GROW_TIME, { y: 0 }, GROW)
			.to(
				x,
				OPEN + (phone ? 0.1 : 0.26) + i * 0.05,
				OPEN + (phone ? 0.26 : 0.5) + i * 0.05,
				{ o: 1 },
				LINEAR,
			);
	const hero = one(".hero", open);
	const fields = all(".sg", open);
	const footLine = one(".foot-line", open);
	const v = phone ? 0.045 : 0.07;
	const heroRadius =
		Number.parseFloat(getComputedStyle(hero).borderTopLeftRadius) || 14;
	const heroBox = boxOf(hero);
	const heroMask = (h: number) => [
		0,
		0,
		Math.max(-1, heroBox.y - cardBox.y + heroBox.h - h + 9),
		0,
		heroRadius,
	];
	film
		.set(hero, { y: fromY, c: heroMask(row.o.h + 9) })
		.to(hero, OPEN, OPEN + GROW_TIME, { y: 0, c: heroMask(cardBox.h) }, GROW)
		.to(hero, OPEN + GROW_TIME, OPEN + GROW_TIME, {
			c: [-40, -40, -40, -40, 0],
		});
	film
		.set(hero, { o: 0 })
		.to(
			hero,
			OPEN + (phone ? 0.04 : 0.17),
			OPEN + (phone ? 0.14 : 0.3),
			{ o: 1 },
			LINEAR,
		);
	for (const [i, x] of fields.entries())
		film
			.set(x, { o: 0, y: 22 })
			.to(x, OPEN + 0.08 + i * v, OPEN + 0.7 + i * v, { y: 0 })
			.to(
				x,
				OPEN + (phone ? 0.04 : 0.08) + i * v,
				OPEN + (phone ? 0.16 : 0.3) + i * v,
				{ o: 1 },
				LINEAR,
			);
	film
		.set(footLine, { o: 0, y: fromY })
		.to(footLine, OPEN, OPEN + GROW_TIME, { y: 0 }, GROW)
		.to(
			footLine,
			OPEN + (phone ? 0.2 : 0.4),
			OPEN + (phone ? 0.36 : 0.7),
			{ o: 1 },
			LINEAR,
		);

	// D. Copy.
	const button = one(".do .cp", fields[1]);
	const buttonBox = boxOf(button);
	const fill = maybe(".fill", button) ?? document.createElement("i");
	fill.className = "fill";
	button.prepend(fill);
	const rollA = one(".roll > .a", button);
	const rollB = one(".roll > .b", button);
	const [copyIcon, doneIcon] = all(".pair .i", button);
	const kbd = maybe("kbd", button);
	const pointer = phone ? one(".finger", el) : one(".pointer", el);
	const tapX = buttonBox.x + buttonBox.w * (phone ? 0.5 : 0.42);
	const tapY = buttonBox.y + buttonBox.h * 0.55;
	for (const x of all(".finger, .pointer", el)) film.set(x, { o: 0 });
	if (phone)
		film
			.set(pointer, { x: tapX, y: tapY, z: 8, s: 1.5 })
			.to(pointer, COPY - 0.18, COPY, { o: 1, s: 1 })
			.to(pointer, COPY + 0.1, COPY + 0.4, { o: 0, s: 1.35 });
	else
		film
			.set(pointer, { x: tapX + 210, y: tapY + 190, z: 70 })
			.to(pointer, COPY - 1.05, COPY - 0.75, { o: 1 }, LINEAR)
			.to(pointer, COPY - 1.1, COPY - 0.12, { x: tapX, y: tapY }, GLIDE)
			.to(pointer, COPY - 0.06, COPY, { s: 0.86 }, LINEAR)
			.to(pointer, COPY + 0.04, COPY + 0.3, { s: 1 }, SETTLE)
			.to(
				pointer,
				COPY + 0.22,
				COPY + 0.95,
				{ x: tapX + 46, y: tapY + 62 },
				GLIDE,
			)
			.to(pointer, COPY + 0.55, COPY + 0.9, { o: 0 }, LINEAR);
	film
		.to(button, COPY - 0.05, COPY + 0.01, { s: 0.955 }, LINEAR)
		.to(button, COPY + 0.04, COPY + 0.34, { s: 1 }, SETTLE)
		.set(fill, { o: 0 })
		.to(fill, COPY, COPY + 0.12, { o: 1 }, LINEAR);
	film.steps(
		(v) => {
			button.style.color = v ? "var(--on-done)" : "";
			for (const x of all(".i", button)) {
				x.style.color = v ? "inherit" : "";
			}
		},
		[0, false],
		[COPY + 0.05, true],
		[COPY + 2.3, false],
	);
	film
		.set(rollA, { yp: 0, o: 1 })
		.to(rollA, COPY + 0.02, COPY + 0.3, { yp: -110, o: 0 })
		.set(rollB, { yp: 110, o: 0 })
		.to(rollB, COPY + 0.05, COPY + 0.4, { yp: 0, o: 1 })
		.set(copyIcon, { o: 1, s: 1 })
		.to(copyIcon, COPY, COPY + 0.14, { o: 0, s: 0.6 })
		.set(doneIcon, { dash: 24 })
		.to(doneIcon, COPY + 0.08, COPY + 0.42, { dash: 0 }, GLIDE);
	if (kbd) film.to(kbd, COPY, COPY + 0.12, { o: 0 }, LINEAR);
	const label = one(".lab", fields[1]);
	const remaining = childOf(label, "span", "remaining");
	const countdown = childOf(fields[1], "i", "countdown");
	const name = one(":scope > :first-child", label);
	film
		.set(remaining, { o: 0, y: 0 })
		.to(remaining, COPY + 0.16, COPY + 0.5, { o: 1, y: phone ? 0 : -8 })
		.to(name, COPY + 0.1, COPY + 0.5, { y: phone ? 0 : -8 })
		.set(countdown, { o: 0, sx: 1 })
		.to(countdown, COPY + 0.05, COPY + 0.2, { o: 1 }, LINEAR)
		.to(countdown, COPY + 0.1, COPY + 30, { sx: 0 }, LINEAR);
	film.steps(
		(v) => {
			remaining.textContent = t(
				"copied, {seconds} s left",
				"kopiert, noch {seconds} s",
			).replace("{seconds}", String(v));
		},
		[0, 30],
		...Array.from({ length: 8 }, (_, i): [number, number] => [
			COPY + 0.6 + i,
			29 - i,
		]),
	);

	// E. The one-time code changes, very close.
	const codeField = fields[2];
	const code = one(".code", codeField);
	const codeBox = boxOf(code);
	const timer = one(".left", codeField);
	const ring = one(".ring .p", timer);
	const seconds = one(":scope > :last-child > :last-child", timer);
	film
		.steps(
			(v) => {
				seconds.textContent = String(v);
			},
			[0, 6],
			[CODE - 1.75, 5],
			[CODE - 1.35, 4],
			[CODE - 0.95, 3],
			[CODE - 0.6, 2],
			[CODE - 0.3, 1],
			[CODE, 30],
			[CODE + 1, 29],
			[CODE + 2, 28],
		)
		.steps(
			(v) => timer.classList.toggle("late", v),
			[0, false],
			[CODE - 1.75, true],
			[CODE, false],
		);
	film
		.set(ring, { dash: 50.27 * (1 - 6 / 30) })
		.to(ring, CODE - 1.75, CODE, { dash: 50.27 }, LINEAR)
		.to(ring, CODE + 0.02, CODE + 0.6, { dash: 0 })
		.to(ring, CODE + 0.7, CODE + 3, { dash: (50.27 * 2.2) / 30 }, LINEAR);
	for (const [i, b] of all("b", code).entries())
		for (const z of all("i", b))
			film
				.set(z, { yp: 0 })
				.to(z, CODE + i * 0.055, CODE + i * 0.055 + 0.55, { yp: -100 }, SETTLE);

	// F. Back: the search empties, the whole list returns, the item stays open. This is the final picture.
	const BACK_TIME = 0.9;
	const down = boxes.openLast.y - cardBox.y;
	change(BACK, 3, 4, BACK_TIME, { steady: true });
	film.to(open, BACK, BACK + BACK_TIME, { y: down }, GROW);
	film
		.to(fill, COPY + 2.3, COPY + 2.31, { o: 0 })
		.to(rollA, COPY + 2.3, COPY + 2.31, { yp: 0, o: 1 })
		.to(rollB, COPY + 2.3, COPY + 2.31, { yp: 110, o: 0 })
		.to(copyIcon, COPY + 2.3, COPY + 2.31, { o: 1, s: 1 })
		.to(doneIcon, COPY + 2.3, COPY + 2.31, { dash: 24 });
	if (kbd) film.to(kbd, COPY + 2.3, COPY + 2.31, { o: 1 });
	film
		.to(remaining, BACK, BACK + 0.25, { o: 0 }, LINEAR)
		.to(name, BACK, BACK + 0.4, { y: 0 })
		.to(countdown, BACK, BACK + 0.25, { o: 0 }, LINEAR);

	// G. Again: the item closes into its row. Then everything is as it was before the search.
	const home = lists[5].find((x) => x.n === ROUND.name) ?? lists[5][0];
	const CLOSE_TIME = 0.6;
	const homeY = home.o.y - boxes.openLast.y;
	change(CLOSE, 4, 5, CLOSE_TIME, { steady: true, closing: home });
	film
		.to(open, CLOSE, CLOSE + CLOSE_TIME, { z: 2 }, GROW)
		.cut(open, CLOSE + CLOSE_TIME, 0)
		.to(
			upper,
			CLOSE,
			CLOSE + CLOSE_TIME,
			{
				y: homeY,
				c: [-room, -room, cardBox.h - home.o.h / 2, -room, 0],
				sx: home.o.w / cardBox.w,
			},
			GROW,
		)
		.to(
			lower,
			CLOSE,
			CLOSE + CLOSE_TIME,
			{
				y: homeY + home.o.h - cardBox.h,
				c: lowerCut(home.o.h / 2),
				sx: home.o.w / cardBox.w,
			},
			GROW,
		)
		.to(upper, CLOSE + CLOSE_TIME * 0.75, CLOSE + CLOSE_TIME, { o: 0 }, LINEAR)
		.to(lower, CLOSE + CLOSE_TIME * 0.75, CLOSE + CLOSE_TIME, { o: 0 }, LINEAR);
	for (const s of [".logo", ".nm"]) {
		const n = one(s, open);
		const v = one(s, home.r);
		const a = boxOf(n);
		const b = boxOf(v);
		film.to(
			n,
			CLOSE,
			CLOSE + CLOSE_TIME,
			{
				x: b.x - a.x,
				y: b.y + b.h / 2 - a.y - a.h / 2 - down,
				s:
					s === ".logo"
						? b.w / a.w
						: Number.parseFloat(getComputedStyle(v).fontSize) /
							Number.parseFloat(getComputedStyle(n).fontSize),
			},
			GROW,
		);
	}
	const leaving: [HTMLElement, number, number][] = [
		[one(".sub", open), 0, 0.16],
		[one(".tools", open), 0, 0.16],
		[hero, 0.16, 0.36],
		[footLine, 0, 0.14],
	];
	for (const [x, v, b] of leaving)
		film
			.to(x, CLOSE, CLOSE + CLOSE_TIME, { y: homeY }, GROW)
			.to(x, CLOSE + v, CLOSE + b, { o: 0 }, LINEAR);
	film
		.to(hero, CLOSE, CLOSE, { c: heroMask(cardBox.h) })
		.to(hero, CLOSE, CLOSE + CLOSE_TIME, { c: heroMask(home.o.h + 9) }, GROW);

	// The camera. In the second lap it looks from the other side.
	const move = (a: number, b: number, z: Partial<View>, k?: Curve) =>
		camera.move(
			a,
			b,
			{ ...z, ry: (z.ry ?? 0) * ROUND.turn, rz: (z.rz ?? 0) * ROUND.turn },
			k,
		);
	const fieldBox = boxes.field;
	const cardX = cardBox.x + cardBox.w / 2;
	const codeView = phone
		? { px: codeBox.x + codeBox.w * 0.82, m: 2.5 }
		: { px: codeBox.x + codeBox.w * 0.86, m: tight ? 4 : 5 };
	const tablet = view.matches(".size-m");
	const searchZoom = phone
		? 1.14
		: tablet
			? 1.12
			: Math.min(1.78, (innerWidth * 0.74) / fieldBox.w);
	const cardZoom = phone
		? 1.04
		: Math.min(1.5, (innerWidth * 0.86) / cardBox.w);
	const copyZoom = tablet ? 1.55 : tight ? 2 : 2.75;
	const buttonAtRight = (m: number) =>
		buttonBox.x + buttonBox.w - (innerWidth / m) * 0.41;
	move(FOCUS, FOCUS + 1.05, {
		px: phone
			? fieldBox.x + fieldBox.w * 0.5
			: tablet
				? width / 2
				: fieldBox.x + fieldBox.w * 0.44,
		py: fieldBox.y + (phone ? 158 : tablet ? 170 : 118),
		m: searchZoom,
		rx: 7,
		ry: phone ? 7 : 13,
		rz: phone ? -1 : -1.4,
	});
	move(
		FOCUS + 1.05,
		OPEN - 0.45,
		{
			px: phone
				? fieldBox.x + fieldBox.w * 0.5
				: tablet
					? width / 2
					: fieldBox.x + fieldBox.w * 0.47,
			py: fieldBox.y + (phone ? 164 : tablet ? 176 : 128),
			m: searchZoom * 1.04,
			rx: 6,
			ry: phone ? 4 : 9,
			rz: -1,
		},
		DRIFT,
	);
	move(OPEN - 0.5, OPEN + 0.75, {
		px: cardX,
		py: cardBox.y + (phone ? 190 : cardBox.h * 0.46),
		m: cardZoom,
		rx: 5,
		ry: phone ? -5 : -9,
		rz: 0.8,
	});
	move(COPY - 1.25, COPY - 0.1, {
		px: phone ? width / 2 + 7 : buttonAtRight(copyZoom),
		py: buttonBox.y + buttonBox.h * 0.5,
		m: phone ? 1.2 : copyZoom,
		rx: 4,
		ry: phone ? -8 : -15,
		rz: 0.6,
	});
	move(
		COPY,
		COPY + 0.75,
		{
			px: phone ? width / 2 + 8 : buttonAtRight(copyZoom) + 6,
			py: buttonBox.y + buttonBox.h * 0.55,
			m: phone ? 1.23 : copyZoom * 1.03,
			rx: 4,
			ry: phone ? -7 : -13,
			rz: 0.5,
		},
		DRIFT,
	);
	move(COPY + 0.7, CODE - 0.5, {
		...codeView,
		py: codeBox.y + codeBox.h / 2,
		rx: 6,
		ry: phone ? 7 : 12,
		rz: -1,
	});
	move(
		CODE - 0.4,
		CODE + 1.25,
		{
			...codeView,
			px: codeView.px + 6,
			m: codeView.m * 1.05,
			py: codeBox.y + codeBox.h / 2,
			rx: 4,
			ry: phone ? 3 : 5,
			rz: -0.4,
		},
		DRIFT,
	);
	move(BACK - 0.35, BACK + 1.35, {});
	if (phone) {
		const z = boxOf(one(".tools", open));
		film
			.to(pointer, COPY + 0.6, COPY + 0.6, {
				x: z.x + 34,
				y: z.y + z.h / 2 + down,
				s: 1.5,
			})
			.to(pointer, CLOSE - 0.22, CLOSE - 0.04, { o: 1, s: 1 })
			.to(pointer, CLOSE + 0.06, CLOSE + 0.36, { o: 0, s: 1.35 });
	}
	film.rest = CLOSE - (phone ? 0.24 : 0.02);
	film.duration = CLOSE + CLOSE_TIME + 0.3;
};

export const roles: Role[] = [
	{ name: "title", el: maybe("h1"), build: headline },
	{
		name: "opening",
		el: maybe("#opening-stage"),
		build: opening,
		laps: 2,
		leans: () => ({
			max: 8,
			over: phoneQuery.matches ? 260 : 190,
			follows: 1.6,
		}),
	},
];
