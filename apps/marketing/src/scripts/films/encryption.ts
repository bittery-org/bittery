import { all, maybe, one, phoneQuery } from "../site";
import {
	addCamera,
	type Box,
	bezier,
	type Curve,
	childOf,
	DRIFT,
	type Film,
	GLIDE,
	GROW,
	LAND,
	LINEAR,
	measureIn,
	mix,
	PUSH,
	type Role,
	round,
	SETTLE,
	VANISH,
	withoutMotion,
} from "./film";

// Three passwords move into the logo as dots and come out as ciphertext. A stranger takes the database, opens an item
// and finds nothing but ciphertext. On the person's own device the password is readable.

type Point = [x: number, y: number];
interface Path {
	length: number;
	/** Where somebody is after this distance, and in which direction they look. */
	at: (distance: number) => [x: number, y: number, angle: number];
}

// A path of points, to travel along by length.
const pathOf = (points: Point[]): Path => {
	const lengths = [0];
	for (let i = 1; i < points.length; i++)
		lengths.push(
			lengths[i - 1] +
				Math.hypot(
					points[i][0] - points[i - 1][0],
					points[i][1] - points[i - 1][1],
				),
		);
	const last = points.length - 1;
	return {
		length: lengths[last],
		at: (s) => {
			if (s <= 0)
				return [
					points[0][0],
					points[0][1],
					Math.atan2(points[1][1] - points[0][1], points[1][0] - points[0][0]),
				];
			let i = 1;
			while (i < last && lengths[i] < s) i++;
			const [a, b] = [points[i - 1], points[i]];
			const e = (s - lengths[i - 1]) / (lengths[i] - lengths[i - 1]);
			return [
				mix(a[0], b[0], e),
				mix(a[1], b[1], e),
				Math.atan2(b[1] - a[1], b[0] - a[0]),
			];
		},
	};
};
/** The points of a cubic Bézier curve. */
const curve = (a: Point, b: Point, c: Point, d: Point, steps = 28): Point[] =>
	Array.from({ length: steps + 1 }, (_, i) => {
		const u = i / steps;
		const v = 1 - u;
		const on = (axis: 0 | 1) =>
			v * v * v * a[axis] +
			3 * v * v * u * b[axis] +
			3 * v * u * u * c[axis] +
			u * u * u * d[axis];
		return [on(0), on(1)];
	});

const encryption = (film: Film) => {
	const el = film.el;
	const phone = phoneQuery.matches;
	const tight = innerWidth < 1241;
	const width = el.clientWidth;
	const height = el.clientHeight;
	const frame = one(".film-window", el);
	const diagram = one(".diagram", el);
	const sources = all(".diagram-source .diagram-row", el);
	const targets = all(".diagram > .diagram-target .diagram-row", el);
	const seal = one(".diagram-seal", el);
	const lines = all(".diagram-lines", el);
	const copy = one(".stolen-copy", el);
	const wall = one(".wall", el);
	const thief = one(".thief", el);
	const pick = [1, 0, 2][film.lap];
	const stream = childOf(frame, "div", "stream");
	if (!stream.firstChild)
		stream.innerHTML =
			sources.map(() => "<i></i>".repeat(9)).join("") +
			targets
				.map((z) =>
					[...one("code", z).textContent]
						.map((c) => `<u${/\d/.test(c) ? ' class="reel"' : ""}>${c}</u>`)
						.join(""),
				)
				.join("");
	const boxes = withoutMotion(el, () => {
		const o = measureIn(frame, width);
		return {
			sources: sources.map((z) => ({
				row: o(z),
				dots: all(".masked i", z).map(o),
			})),
			targets: targets.map((z) => ({ row: o(z), code: o(one("code", z)) })),
			seal: o(one(".diagram-seal svg", el)),
			lines: lines.map(o),
		};
	});
	const center = {
		x: boxes.seal.x + boxes.seal.w / 2,
		y: boxes.seal.y + boxes.seal.h / 2,
	};
	const camera = addCamera(film, one(".world", el), {
		x: width / 2,
		y: height / 2,
	});
	const beads = all("i", stream);
	const GLYPHS = 30;
	const glyphs = targets.map((_, k) =>
		all("u", stream).slice(k * GLYPHS, k * GLYPHS + GLYPHS),
	);
	const glyphWidth = boxes.targets[0].code.w / GLYPHS;
	const dotRadius = boxes.sources[0].dots[0].w / 2;
	copy.style.left = `${boxes.targets[0].row.x}px`;
	copy.style.width = `${boxes.targets[0].row.w}px`;
	copy.style.top = `${boxes.targets[0].row.y}px`;
	for (const u of all("u", stream)) {
		u.style.width = `${glyphWidth}px`;
	}

	// The paths. On a desktop they run across, on a phone from top to bottom: in along the rows, out as a snake of letters.
	const middle = (z: Box) => z.y + z.h / 2;
	const inward = boxes.sources.map((q): Point[] => {
		const y = middle(q.row);
		const x0 = q.dots[0].x + dotRadius;
		return phone
			? [
					[x0, y],
					[center.x + 26, y],
					...curve(
						[center.x + 26, y],
						[center.x + 6, y],
						[center.x, y + 6],
						[center.x, y + 26],
						10,
					),
					[center.x, center.y],
				]
			: [
					[x0, y],
					...curve(
						[boxes.lines[0].x + 16, y],
						[
							mix(boxes.lines[0].x + 16, center.x - boxes.seal.w * 0.7, 0.52),
							y,
						],
						[
							mix(boxes.lines[0].x + 16, center.x - boxes.seal.w * 0.7, 0.48),
							center.y,
						],
						[center.x - boxes.seal.w * 0.7, center.y],
					),
					[center.x, center.y],
				];
	});
	const outward = boxes.targets.map((c): Point[] => {
		const y = middle(c.row);
		const x0 = c.code.x;
		const e = x0 + GLYPHS * glyphWidth;
		return phone
			? [
					[center.x, center.y],
					[center.x, center.y + boxes.seal.h * 0.62],
					...curve(
						[center.x, center.y + boxes.seal.h * 0.62],
						[center.x, y - 34],
						[center.x - 14, y - 42],
						[x0 + 34, y - 42],
						16,
					),
					...curve(
						[x0 + 34, y - 42],
						[x0 - 30, y - 42],
						[x0 - 30, y],
						[x0 + 34, y],
						16,
					),
					[e, y],
				]
			: [
					[center.x, center.y],
					...curve(
						[center.x + boxes.seal.w * 0.7, center.y],
						[
							mix(
								center.x + boxes.seal.w * 0.7,
								boxes.lines[1].x + boxes.lines[1].w - 16,
								0.52,
							),
							center.y,
						],
						[
							mix(
								center.x + boxes.seal.w * 0.7,
								boxes.lines[1].x + boxes.lines[1].w - 16,
								0.48,
							),
							y,
						],
						[boxes.lines[1].x + boxes.lines[1].w - 16, y],
					),
					[e, y],
				];
	});
	const inPaths = inward.map(pathOf);
	const outPaths = outward.map(pathOf);
	if (phone) {
		if (!maybe(".threads", frame))
			diagram.insertAdjacentHTML(
				"beforebegin",
				'<svg class="threads"><path/><path/><path/><path/></svg>',
			);
		const d = (points: Point[]) =>
			`M${points.map((p) => p.map((v) => v.toFixed(1)).join(" ")).join("L")}`;
		for (const [i, p] of all(".threads path", frame).entries()) {
			p.setAttribute(
				"d",
				i < 3
					? d(inward[i].slice(1))
					: `M${center.x} ${center.y}V${boxes.targets[0].row.y + 4}`,
			);
			p.setAttribute("pathLength", "100");
			p.style.strokeDasharray = "100 200";
			film
				.set(p, { dash: 100 })
				.to(
					p,
					0.3 + (i === 3 ? 0.45 : (2 - i) * 0.08),
					0.95 + (i === 3 ? 0.45 : 0),
					{ dash: 0 },
					GLIDE,
				);
		}
	}

	// A. Arrival.
	const START = 1.1;
	film.loopFrom = START;
	const plains = sources.map((z) => one(".plain", z));
	const dots = sources.map((z) => one(".masked", z));
	const plain = plains[pick];
	for (const [i, x] of plains.entries()) {
		x.style.visibility = i === pick ? "" : "hidden";
		x.style.right = getComputedStyle(dots[i]).marginRight;
	}
	for (const [i, z] of sources.entries())
		film
			.set(z, {
				x: phone ? 0 : 30,
				y: phone ? 10 + i * 8 : (i - 1) * 26,
				z: (phone ? 26 : tight ? 90 : 170) - i * (phone ? 9 : 36),
				ry: phone ? 0 : 24,
				rx: phone ? 22 : 0,
			})
			.to(z, 0.02 + i * 0.06, 0.95 + i * 0.07, {
				x: 0,
				y: 0,
				z: 0,
				ry: 0,
				rx: 0,
			});
	const [sourceName, targetName] = all(".diagram .diagram-name", el);
	film
		.set(sourceName, { o: 0, z: 40 })
		.to(sourceName, 0.2, 0.5, { o: 1 }, LINEAR)
		.to(sourceName, 0.2, 0.9, { z: 0 });
	film.set(seal, { s: 0.94, z: 140 }).to(seal, 0.1, 0.95, { s: 1, z: 6 }, LAND);
	if (!phone)
		for (const [i, l] of lines.entries()) {
			const p = one("path", l);
			p.setAttribute("pathLength", "100");
			p.style.strokeDasharray = "100 200";
			film
				.set(p, { dash: 100 })
				.to(p, 0.35 + i * 0.3, 0.95 + i * 0.35, { dash: 0 }, GLIDE);
		}
	for (const z of targets) film.set(z, { o: 0 });

	// B. In as dots, out as letters.
	const IN = 0.8;
	const IN_TIME = phone ? 1.05 : 1.15;
	const OUT = IN + (phone ? 0.6 : 0.75);
	const OUT_TIME = phone ? 1.2 : 1.6;
	const ARRIVED = OUT + OUT_TIME + (phone ? 0.95 : 0.3);
	const PACE = phone ? bezier(0.4, 0.15, 0.25, 1) : LAND;
	{
		const a = ARRIVED - (phone ? 0.42 : 1.1);
		film
			.set(targetName, { o: 0, z: 40 })
			.to(targetName, a, a + 0.35, { o: 1 }, LINEAR)
			.to(targetName, a, a + 0.7, { z: 0 });
	}
	film.eachFrame((t) => {
		const running = t > IN - 0.02 && t < ARRIVED + 0.02;
		stream.style.visibility = running ? "visible" : "hidden";
		if (!running) return;
		beads.forEach((p, j) => {
			const k = Math.floor(j / 9);
			const i = j % 9;
			const q = boxes.sources[k];
			const w = inPaths[k];
			const v = LINEAR((t - IN - (phone ? k * 0.14 : k * 0.13)) / IN_TIME);
			const e = v * v * (2.1 - 1.1 * v);
			const a0 = q.dots[i].x - q.dots[0].x;
			// On narrow screens some of the dots are hidden.
			if (!q.dots[i].w) {
				p.style.opacity = "0";
				return;
			}
			let x: number;
			let y: number;
			let s: number;
			if (phone) {
				s = e * (w.length + q.dots[q.dots.length - 1].x - q.dots[0].x + 8) - a0;
				[x, y] =
					s <= 0
						? [
								q.dots[i].x +
									dotRadius -
									e *
										(w.length + q.dots[q.dots.length - 1].x - q.dots[0].x + 8),
								middle(q.row),
							]
						: w.at(s);
			} else {
				s = a0 + e * (w.length + 20);
				[x, y] = w.at(s);
			}
			const visible = s < w.length - 6;
			p.style.opacity = visible ? "1" : "0";
			if (visible)
				p.style.transform = `translate(${round(x - dotRadius)}px,${round(y - dotRadius)}px)`;
		});
		for (const [k, line] of glyphs.entries()) {
			const c = boxes.targets[k];
			const w = outPaths[k];
			const v = LINEAR(
				(t - OUT - (phone ? (2 - k) * 0.44 : k === 1 ? 0 : 0.2)) / OUT_TIME,
			);
			const head = PACE(v) * w.length;
			for (const [i, u] of line.entries()) {
				const s = head - (GLYPHS - i - 0.5) * glyphWidth;
				const [x, y, r] = w.at(s);
				const fadeIn =
					phone || k === 1
						? s < boxes.seal.w * 0.3
							? 0
							: 1
						: (s - boxes.seal.w * 1.1) / 26;
				const fadeOut =
					(c.row.x + c.row.w - x) / (c.row.w * (phone ? 0.1 : 0.28));
				const fadeLeft = phone ? (x - c.row.x + 30) / 30 : 1;
				u.style.opacity = String(
					round(Math.max(0, Math.min(1, fadeIn, fadeOut, fadeLeft))),
				);
				u.style.transform = `translate(${round(x - glyphWidth / 2)}px,${round(y - 16)}px) rotate(${round(r)}rad)`;
			}
		}
	});
	for (const [_k, p] of dots.entries())
		film
			.set(p, { o: 1 })
			.to(p, IN - 0.02, IN - 0.02, { o: 0 })
			.to(p, ARRIVED - 0.7, ARRIVED - 0.3, { o: 1 }, LINEAR);
	for (const z of targets) film.cut(z, ARRIVED, 1);
	for (const i of [0, 1, 2, 3]) {
		const a = IN + (phone ? 0.75 : 0.85) + i * 0.2;
		film
			.to(seal, a, a + 0.08, { s: 1.06 }, LINEAR)
			.to(seal, a + 0.08, a + (i < 3 ? 0.19 : 0.5), { s: 1 }, LAND);
	}

	// C. A strange pointer comes, takes the database and opens an item.
	const STEAL = ARRIVED + 0.12;
	const OPEN = STEAL + 1.3;
	const GROW_TIME = 0.7;
	const DROP = OPEN + 2.0;
	const REVEAL = DROP + 0.75;
	const rows = all(".stolen-copy > .diagram-row", el);
	const board = one(".board", copy);
	const copyName = one(".diagram-name", copy);
	const px = boxes.targets[0].row.x + boxes.targets[0].row.w / 2;
	const py =
		(middle(boxes.targets[0].row) + middle(boxes.targets[2].row)) / 2 -
		(phone ? 8 : 22);
	const kx = width / 2 - px;
	const ky = height / 2 - py + (phone ? -54 : 0);
	const depth = phone ? 16 : tight ? 60 : 120;
	const grab = [px + (phone ? 60 : 70), middle(boxes.targets[1].row) + 22];
	const entry = [
		width / 2 + (phone ? 46 : 90),
		ky + middle(boxes.targets[pick].row) + (phone ? 4 : 16),
	];
	const thiefDepth = depth + (phone ? 24 : 90);
	film
		.set(copy, { o: 0, x: 0, y: 0, z: 8, rx: 0, ry: 0 })
		.cut(copy, STEAL, 1)
		.to(copy, STEAL, STEAL + 1.0, { x: kx, y: ky, z: depth }, PUSH)
		.to(
			copy,
			STEAL,
			STEAL + 0.36,
			{ ry: phone ? 0 : -15, rx: phone ? 9 : 5, rz: phone ? -3 : -2 },
			GLIDE,
		)
		.to(copy, STEAL + 0.4, STEAL + 1.15, { ry: 0, rx: 0, rz: 0 }, LAND);
	film
		.set(board, { o: 0 })
		.to(board, STEAL, STEAL + 0.1, { o: 1 }, LINEAR)
		.set(copyName, { o: 0, y: 8 })
		.to(copyName, STEAL + 0.3, STEAL + 0.55, { o: 1 }, LINEAR)
		.to(copyName, STEAL + 0.3, STEAL + 0.8, { y: 0 });
	// While the copy takes off, the rows exist only once.
	for (const z of targets)
		film
			.cut(z, STEAL + 0.02, 0)
			.to(z, STEAL + 0.45, STEAL + 0.85, { o: 1 }, LINEAR);
	film
		.to(targetName, STEAL, STEAL + 0.05, { o: 0 }, LINEAR)
		.to(targetName, STEAL + 0.45, STEAL + 0.85, { o: 1 }, LINEAR);
	film
		.set(diagram, { o: 1, z: 0 })
		.to(diagram, STEAL + 0.05, STEAL + 1, { z: phone ? -140 : -240 }, GROW)
		.to(diagram, STEAL + 0.05, STEAL + 0.5, { o: phone ? 0.1 : 0.22 }, LINEAR);
	const threads = maybe(".threads", frame);
	if (threads)
		film
			.set(threads, { o: 1 })
			.to(threads, STEAL + 0.05, STEAL + 0.4, { o: 0 }, LINEAR)
			.to(threads, DROP + 0.6, DROP + 0.95, { o: 1 }, LINEAR);
	film
		.set(thief, {
			x: grab[0] + (phone ? 90 : 330),
			y: grab[1] + (phone ? 150 : 250),
			z: 60,
			o: 0,
		})
		.to(thief, STEAL - 0.95, STEAL - 0.75, { o: 1 }, LINEAR)
		.to(
			thief,
			STEAL - 0.95,
			STEAL - 0.12,
			{ x: grab[0], y: grab[1], z: 20 },
			GLIDE,
		)
		.to(thief, STEAL - 0.08, STEAL, { s: 0.88 }, LINEAR)
		.to(thief, STEAL, STEAL + 1.0, { x: grab[0] + kx, y: grab[1] + ky }, PUSH)
		.to(thief, STEAL, STEAL + 0.3, { z: thiefDepth }, GLIDE)
		.to(thief, STEAL + 0.95, STEAL + 1.15, { s: 1 }, SETTLE)
		.to(thief, STEAL + 1.0, OPEN - 0.06, { x: entry[0], y: entry[1] }, GLIDE)
		.to(thief, OPEN - 0.06, OPEN, { s: 0.86 }, LINEAR)
		.to(thief, OPEN + 0.03, OPEN + 0.3, { s: 1 }, SETTLE)
		.to(
			thief,
			OPEN + 0.45,
			OPEN + 0.95,
			{ x: width / 2 - (phone ? 120 : 190), y: height / 2 - (phone ? 30 : 46) },
			GLIDE,
		)
		.to(
			thief,
			OPEN + 0.95,
			OPEN + 1.4,
			{ x: width / 2 + (phone ? 70 : 170), y: height / 2 - (phone ? 26 : 40) },
			DRIFT,
		)
		.to(
			thief,
			OPEN + 1.4,
			OPEN + 1.75,
			{ x: width / 2 - (phone ? 60 : 40), y: height / 2 + (phone ? 40 : 62) },
			GLIDE,
		)
		.to(
			thief,
			DROP - 0.05,
			DROP + 0.6,
			{ x: width + (phone ? 60 : 160), y: height * 0.86 },
			VANISH,
		)
		.to(thief, DROP + 0.3, DROP + 0.6, { o: 0 }, LINEAR);

	// The item grows as in the app. There is nothing readable in it.
	const [upper, lower] = [one(".upper", wall), one(".lower", wall)];
	const texts = all(".wall-text", wall);
	const text = texts[pick];
	const wallHeight = wall.offsetHeight;
	const rowHeight = rows[0].offsetHeight;
	const wallTop =
		(rows[0].offsetTop + rows[2].offsetTop + rowHeight) / 2 -
		wallHeight / 2 +
		(phone ? 48 : 14);
	const fromY = rows[pick].offsetTop - wallTop;
	const room = 120;
	const SEAM = 50;
	const ty = fromY + rowHeight / 2 - wallHeight / 2;
	const tc = [
		(wallHeight - rowHeight) / 2,
		0,
		(wallHeight - rowHeight) / 2,
		0,
		0,
	];
	const lowerCut = (h: number) => [58 - h, -room, -room, -room, 0];
	for (const x of texts) {
		x.style.display = x === text ? "" : "none";
	}
	wall.style.top = `${wallTop}px`;
	const grow = (a: number, d: number, opening: boolean, k: Curve) => {
		const upperClosed = {
			y: fromY,
			c: [-room, -room, wallHeight - rowHeight / 2, -room, 0],
		};
		const upperOpen = { y: 0, c: [-room, -room, SEAM, -room, 0] };
		const lowerClosed = {
			y: fromY + rowHeight - wallHeight,
			c: lowerCut(rowHeight / 2),
		};
		const lowerOpen = { y: 0, c: lowerCut(SEAM) };
		film
			.to(upper, a, a, opening ? upperClosed : upperOpen)
			.to(upper, a, a + d, opening ? upperOpen : upperClosed, k)
			.to(lower, a, a, opening ? lowerClosed : lowerOpen)
			.to(lower, a, a + d, opening ? lowerOpen : lowerClosed, k)
			.to(text, a, a, {
				y: opening ? ty : 0,
				c: opening ? tc : [0, 0, 0, 0, 0],
			})
			.to(
				text,
				a,
				a + d,
				{ y: opening ? 0 : ty, c: opening ? [0, 0, 0, 0, 0] : tc },
				k,
			);
	};
	film
		.set(upper, { y: fromY })
		.set(lower, { y: fromY + rowHeight - wallHeight })
		.set(wall, { o: 0, z: 0 })
		.cut(wall, OPEN, 1)
		.to(wall, OPEN, OPEN + GROW_TIME, { z: phone ? 14 : 40 }, GROW);
	grow(OPEN, GROW_TIME, true, GROW);
	for (const [i, r] of rows.entries()) {
		film
			.set(r, { o: 1, y: 0 })
			.to(r, OPEN, OPEN + GROW_TIME, { y: (i - pick) * 60 }, GROW)
			.to(
				r,
				OPEN + (i === pick ? 0 : 0.05),
				OPEN + (i === pick ? 0.1 : 0.3),
				{ o: 0 },
				LINEAR,
			);
	}
	all("span", text).forEach((s, i, a) => {
		const d = Math.abs(i - (a.length - 1) / 2);
		film
			.set(s, { o: 0 })
			.to(
				s,
				OPEN + 0.02 + d * 0.035,
				OPEN + 0.14 + d * 0.035,
				{ o: 1 },
				LINEAR,
			);
	});

	// D. The stranger drops it. On the person's own device the password is readable. This is the final picture.
	film
		.to(
			copy,
			DROP,
			DROP + 0.7,
			{ rx: 98, y: ky + (phone ? 70 : 60), z: depth + (phone ? 60 : 130) },
			bezier(0.6, 0, 0.8, 0.7),
		)
		.cut(copy, DROP + 0.68, 0)
		.to(diagram, DROP + 0.4, DROP + 1.25, { z: 0 }, LAND)
		.to(diagram, DROP + 0.38, DROP + 0.8, { o: 1 }, LINEAR);
	const letters = all("b", plain);
	const pickedDots = all("i", dots[pick]).filter((x) => x.offsetWidth);
	for (const [_k, p] of dots.entries())
		for (const i of all("i", p)) film.set(i, { o: 1, s: 1 });
	for (const [i, p] of pickedDots.entries())
		film.to(
			p,
			REVEAL + i * 0.02,
			REVEAL + 0.12 + i * 0.02,
			{ o: 0, s: 0.4 },
			LINEAR,
		);
	for (const [i, b] of letters.entries())
		film
			.set(b, { o: 0, y: 12 })
			.to(
				b,
				REVEAL + 0.05 + i * 0.028,
				REVEAL + 0.16 + i * 0.028,
				{ o: 1 },
				LINEAR,
			)
			.to(b, REVEAL + 0.05 + i * 0.028, REVEAL + 0.5 + i * 0.028, { y: 0 });
	film.rest = REVEAL + 1.5;
	// Again.
	const AGAIN = film.rest + 0.02;
	for (const [i, b] of letters.entries())
		film.to(b, AGAIN + i * 0.012, AGAIN + 0.12 + i * 0.012, { o: 0 }, LINEAR);
	for (const [i, p] of pickedDots.entries())
		film.to(
			p,
			AGAIN + 0.12 + i * 0.02,
			AGAIN + 0.32 + i * 0.02,
			{ o: 1, s: 1 },
			SETTLE,
		);
	for (const [i, z] of targets.entries())
		film.to(z, AGAIN + i * 0.05, AGAIN + 0.25 + i * 0.05, { o: 0 }, LINEAR);
	film.to(targetName, AGAIN, AGAIN + 0.2, { o: 0 }, LINEAR);
	film.duration = AGAIN + 0.6;

	// The camera moves with the letters, from left to right.
	const zoom = phone ? 1 : tight ? 1.12 : 1.22;
	if (phone) {
		camera.move(0.4, IN + 0.7, { py: center.y - 40, m: 1, rx: 12, ry: 5 });
		camera.move(
			IN + 0.7,
			ARRIVED - 0.2,
			{ py: center.y + 12, m: 0.98, rx: -10, ry: -4 },
			PUSH,
		);
		camera.move(ARRIVED - 0.2, STEAL + 1, {});
		camera.move(OPEN, OPEN + 0.9, { m: 1.03, rx: 3, ry: 4 });
		camera.move(OPEN + 0.9, DROP, { m: 1.05, rx: 2, ry: -4 }, DRIFT);
		camera.move(DROP + 0.1, DROP + 1.3, {});
	} else {
		camera.move(0.5, IN + 0.75, {
			px: boxes.sources[0].row.x + boxes.sources[0].row.w * 0.78,
			m: zoom,
			rx: 6,
			ry: 15,
			rz: -1.2,
		});
		camera.move(
			IN + 0.7,
			ARRIVED - 0.3,
			{
				px: boxes.targets[0].row.x + boxes.targets[0].row.w * 0.3,
				m: zoom * 1.02,
				rx: 5,
				ry: -14,
				rz: 1,
			},
			PUSH,
		);
		camera.move(STEAL, STEAL + 1.1, { m: 1.02 });
		camera.move(OPEN, OPEN + 0.9, { m: 1.1, rx: 2, ry: 6 });
		camera.move(OPEN + 0.9, DROP, { m: 1.14, rx: 1, ry: -5 }, DRIFT);
		camera.move(DROP, DROP + 1.2, {});
	}
};

export const roles: Role[] = [
	{
		name: "encryption",
		el: maybe("#diagram"),
		build: encryption,
		threshold: 0.5,
		laps: 3,
		leans: () => ({ max: 0, follows: 1.2 }),
	},
];
