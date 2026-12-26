import { all, maybe, one, phoneQuery } from "../site";
import {
	addCamera,
	type Box,
	bezier,
	DRIFT,
	type Film,
	GLIDE,
	GROW,
	LAND,
	LINEAR,
	type Look,
	measureIn,
	type Role,
	SETTLE,
	SLIDE,
	withoutMotion,
} from "./film";

// One camera move without a cut. A new item lands on the desktop, and the camera flies with it to the phone and on into
// the browser. Second lap: it gets a star on the phone, and then the desktop has the star too.
const FLY = bezier(0.5, 0, 0.2, 1);
const devices = (film: Film) => {
	const el = film.el;
	const phone = phoneQuery.matches;
	const width = el.clientWidth;
	const height = el.clientHeight;
	const frame = one(".film-window", el);
	const desktop = one(".device-desktop", el);
	const handset = one(".device-phone", el);
	const browser = one(".device-browser", el);
	const starring = film.lap === 1;
	const [flying] = all(".flying-item", el);
	const spark = one(".spark", el);
	const desktopRows = all(".i-view .row", desktop);
	const handsetRows = all(".device-list .row", handset);
	const browserRows = all(".rows.here .row", browser);
	const card = one(".device-card", handset);
	const starButton =
		maybe('.device-card .tools .icon:has([href="#i-star"])', handset) ??
		one('.device-card button:has([href="#i-star"])', handset);
	const name = one(".nm", desktopRows[0]);
	if (!maybe(".star", name))
		name.insertAdjacentHTML(
			"beforeend",
			'<svg class="fav star" viewBox="0 0 24 24"><use href="#i-star"/></svg>',
		);
	const star = one(".star", name);
	const boxes = withoutMotion(el, () => {
		const o = measureIn(frame, width);
		return {
			desktopRow: o(desktopRows[0]),
			desktopNext: o(desktopRows[1]),
			handsetRow: o(handsetRows[0]),
			handsetNext: o(handsetRows[1]),
			browserRow: o(browserRows[2]),
			browserBefore: o(browserRows[1]),
			desktop: o(desktop),
			handset: o(handset),
			browser: o(browser),
			flying: o(flying),
			button: o(one("svg", starButton)),
			star: o(star),
			card: o(card),
			spark: o(spark),
		};
	});
	const camera = addCamera(film, one(".world", el), {
		x: width / 2,
		y: height / 2,
	});
	const START = 1.25;
	const centerOf = (r: Box) => [r.x + r.w / 2, r.y + r.h / 2];
	film.loopFrom = START;

	// A. The three devices lie on top of each other and move apart.
	const cx = width / 2;
	const spread = phone ? 0.35 : 0.72;
	film
		.set(desktop, {
			x: (cx - boxes.desktop.x - boxes.desktop.w / 2) * spread,
			z: phone ? -160 : -240,
			ry: 34,
			y: 50,
		})
		.to(desktop, 0, 1.15, { x: 0, z: 0, ry: 0, y: 0 }, bezier(0.3, 0, 0.1, 1));
	film
		.set(browser, {
			x: (cx - boxes.browser.x - boxes.browser.w / 2) * spread,
			z: phone ? -160 : -240,
			ry: -34,
			y: 50,
		})
		.to(
			browser,
			0.04,
			1.2,
			{ x: 0, z: 0, ry: 0, y: 0 },
			bezier(0.3, 0, 0.1, 1),
		);
	film
		.set(handset, { y: phone ? 120 : 190, z: phone ? 60 : 130, rx: -26 })
		.to(handset, 0.05, 1.2, { y: 0, z: 0, rx: 0 }, bezier(0.25, 0.3, 0.1, 1));
	for (const x of all(".pointer, .finger", el)) film.set(x, { o: 0 });

	// A list makes room for the new item or closes again.
	const counts = all(".cnt, .sortline p", el).filter((x) =>
		/^\d/.test(x.textContent.trim()),
	);
	const present = starring;
	const makeRoom = (
		rows: HTMLElement[],
		index: number,
		h: number,
		openAt: number | null,
		closed?: number,
	) => {
		for (const [i, r] of rows.entries()) {
			if (i === index) {
				film.set(r, { o: present ? 1 : 0 });
				if (openAt) film.cut(r, openAt + 0.42, 1);
				if (closed) film.to(r, closed, closed + 0.2, { o: 0 }, LINEAR);
			} else if (i > index) {
				film.set(r, { y: present ? 0 : -h });
				if (openAt) film.to(r, openAt, openAt + 0.5, { y: 0 }, GROW);
				if (closed) film.to(r, closed + 0.08, closed + 0.55, { y: -h }, GROW);
			}
		}
	};
	const desktopStep = boxes.desktopNext.y - boxes.desktopRow.y;
	const handsetStep = boxes.handsetNext.y - boxes.handsetRow.y;
	const browserStep = boxes.browserRow.y - boxes.browserBefore.y;
	// Where the flying item lies above the three lists.
	const openAt = (r: Box, s: number) => ({
		x: r.x - boxes.flying.x - (boxes.flying.w * (1 - s)) / 2,
		y: r.y + r.h / 2 - boxes.flying.y - boxes.flying.h / 2,
		s,
	});
	const onDesktop = openAt(
		boxes.desktopRow,
		Math.min(1, (boxes.desktopRow.h / boxes.flying.h) * 1.02),
	);
	const onHandset = openAt(
		boxes.handsetRow,
		Math.min(1.02, boxes.handsetRow.w / boxes.flying.w),
	);
	const onBrowser = openAt(
		boxes.browserRow,
		Math.min(0.96, boxes.browserRow.w / boxes.flying.w),
	);
	film.set(flying, { ...onDesktop, z: 0, o: 0 }).set(spark, { o: 0 });
	// How far apart the devices stand while the camera moves.
	const gap = phone ? 46 : 90;

	if (!starring) {
		const LAND1 = START + 1.1;
		const LIFT1 = LAND1 + 0.5;
		const FLIGHT = 1.1;
		const LAND2 = LIFT1 + FLIGHT;
		const LIFT2 = LAND2 + 0.42;
		const LAND3 = LIFT2 + FLIGHT;
		const BACK = LAND3 + 0.4;
		const TAP = BACK + 1.25;
		for (const [i, z] of counts.entries())
			film.steps(
				(v) => {
					z.textContent = (z.textContent ?? "").replace(/\d+/, String(v));
				},
				[0, 7],
				[i ? LAND2 : LAND1, 8],
			);
		// B. The new item lands in the list on the desktop.
		film
			.to(flying, LAND1 - 0.8, LAND1 - 0.8, {
				...onDesktop,
				x: onDesktop.x + (phone ? 20 : 120),
				y: onDesktop.y - (phone ? 40 : 46),
				z: phone ? 230 : 430,
				rx: 18,
				ry: -16,
				rz: -6,
			})
			.to(flying, LAND1 - 0.8, LAND1 - 0.62, { o: 1 }, LINEAR)
			.to(
				flying,
				LAND1 - 0.8,
				LAND1,
				{ ...onDesktop, z: phone ? 14 : 24, rx: 0, ry: 0, rz: 0 },
				bezier(0.55, 0, 0.15, 1),
			);
		makeRoom(desktopRows, 0, desktopStep, LAND1 - 0.5);
		// C. It takes off again and flies across. The camera stays with it.
		const fly = (
			a: number,
			target: Partial<Look>,
			depth: number,
			turn: number,
		) =>
			film
				.to(flying, a, a + FLIGHT, target, FLY)
				.to(flying, a, a + FLIGHT * 0.36, { z: phone ? 150 : 250 }, LAND)
				.to(
					flying,
					a + 0.08,
					a + FLIGHT * 0.46,
					{ rx: -16, ry: turn, rz: turn * 0.22 },
					GLIDE,
				)
				.to(
					flying,
					a + FLIGHT * 0.46,
					a + FLIGHT * 0.92,
					{ rx: 0, ry: 0, rz: 0 },
					GLIDE,
				)
				.to(flying, a + FLIGHT * 0.46, a + FLIGHT, { z: depth }, FLY);
		fly(LIFT1, onHandset, gap + 4, 26);
		makeRoom(handsetRows, 0, handsetStep, LAND2 - 0.5);
		fly(LIFT2, onBrowser, 4, 26);
		makeRoom(browserRows, 2, browserStep, LAND3 - 0.5);
		film.to(flying, LAND3 + 0.02, LAND3 + 0.14, { o: 0 }, LINEAR);
		// The phone steps aside first and then meets the item. It stands straight when the item lands, so nothing cuts into
		// something else.
		film
			.to(
				handset,
				START - 0.1,
				START + 0.75,
				{ x: phone ? 150 : 250, z: -30, ry: phone ? -14 : -20 },
				FLY,
			)
			.to(handset, LIFT1 + 0.05, LAND2 - 0.05, { x: 0, z: gap, ry: 0 }, FLY)
			.to(
				handset,
				LIFT2 + 0.3,
				LIFT2 + 1,
				{ ry: phone ? 12 : 17, z: gap - 40 },
				GLIDE,
			)
			.to(handset, BACK, BACK + 1.1, { z: 0, ry: 0 }, GLIDE);
		film
			.to(
				desktop,
				LIFT1 + 0.2,
				LIFT1 + 1,
				{ ry: phone ? 5 : 10, z: -40 },
				GLIDE,
			)
			.to(desktop, BACK, BACK + 1.1, { ry: 0, z: 0 }, GLIDE)
			.to(browser, START, START + 0.8, { ry: phone ? -8 : -14, z: -90 }, GLIDE)
			.to(browser, LIFT2 + 0.1, LAND3 - 0.05, { ry: 0, z: 0 }, FLY);
		// D. All three have it. It opens on the phone, which is the final picture.
		const cardBox = boxes.card;
		const r = boxes.handsetRow;
		const closed = [
			r.y - cardBox.y,
			8,
			cardBox.y + cardBox.h - r.y - r.h,
			8,
			14,
		];
		const pointer = one(phone ? ".finger" : ".pointer", el);
		const [tx, ty] = [r.x + r.w * 0.55, r.y + r.h * 0.6];
		film
			.set(card, { o: 0, c: closed })
			.cut(card, TAP, 1)
			.to(card, TAP, TAP + 0.62, { c: [0, 0, 0, 0, 0] }, GROW);
		for (const [i, x] of all(
			".device-card .hero, .device-card .foot-line",
			handset,
		).entries())
			film
				.set(x, { o: 0, y: 40 })
				.to(x, TAP + 0.12 + i * 0.08, TAP + 0.7 + i * 0.08, { y: 0 })
				.to(x, TAP + 0.12 + i * 0.08, TAP + 0.36 + i * 0.08, { o: 1 }, LINEAR);
		if (phone)
			film
				.to(pointer, TAP - 0.5, TAP - 0.5, { x: tx, y: ty, z: 10, s: 1.5 })
				.to(pointer, TAP - 0.2, TAP - 0.02, { o: 1, s: 1 })
				.to(pointer, TAP + 0.08, TAP + 0.36, { o: 0, s: 1.35 });
		else
			film
				.to(pointer, TAP - 1, TAP - 1, { x: tx + 210, y: ty + 170, z: 30 })
				.to(pointer, TAP - 0.8, TAP - 0.6, { o: 1 }, LINEAR)
				.to(pointer, TAP - 0.8, TAP - 0.1, { x: tx, y: ty }, GLIDE)
				.to(pointer, TAP - 0.06, TAP, { s: 0.86 }, LINEAR)
				.to(pointer, TAP + 0.03, TAP + 0.3, { s: 1 }, SETTLE)
				.to(pointer, TAP + 0.4, TAP + 0.7, { o: 0 }, LINEAR);
		film
			.set(star, { o: 0 })
			.steps((v) => starButton.classList.toggle("star-button", v), [0, false]);

		const near = phone ? 1.12 : Math.min(1.85, innerWidth / 780);
		const pan = (r: Box, dx = 0) => ({
			px: Math.min(r.w, 330) / 2 + r.x + dx,
			py: r.y + r.h * 1.7,
		});
		camera.move(
			START - 0.15,
			LAND1 - 0.1,
			{ ...pan(boxes.desktopRow, 20), m: near, rx: 9, ry: 17, rz: -1.5 },
			SLIDE,
		);
		camera.move(
			LAND1 - 0.1,
			LIFT1 + 0.1,
			{ ...pan(boxes.desktopRow, 40), m: near * 1.03, rx: 7, ry: 12, rz: -1 },
			DRIFT,
		);
		camera.move(
			LIFT1 + 0.08,
			LAND2 + 0.12,
			{
				...pan(boxes.handsetRow),
				m: near * (phone ? 1.02 : 0.96),
				rx: 6,
				ry: phone ? -9 : -14,
				rz: 1.2,
			},
			FLY,
		);
		camera.move(
			LAND2 + 0.12,
			LIFT2 + 0.1,
			{ ...pan(boxes.handsetRow, 14), m: near, rx: 5, ry: -4, rz: 0.6 },
			DRIFT,
		);
		camera.move(
			LIFT2 + 0.08,
			LAND3 + 0.12,
			{ ...pan(boxes.browserRow, 20), m: near, rx: 8, ry: -19, rz: 1.6 },
			FLY,
		);
		camera.move(BACK, BACK + 1.35, {}, SLIDE);
		film.rest = TAP + 1.3;
		film.duration = film.rest + 0.05;
	} else {
		// Second lap: a star travels from the phone to the desktop.
		const TAP = START + 1.15;
		const FLIGHT = 1.05;
		const ARRIVE = TAP + 0.16 + FLIGHT;
		const BACK = ARRIVE + 0.75;
		const LEAVE = BACK + 1.55;
		const pointer = one(phone ? ".finger" : ".pointer", el);
		const [sx, sy] = centerOf(boxes.button);
		const [zx, zy] = centerOf(boxes.star);
		const [ux, uy] = centerOf(boxes.spark);
		for (const z of counts)
			film.steps(
				(v) => {
					z.textContent = (z.textContent ?? "").replace(/\d+/, String(v));
				},
				[0, 8],
				[LEAVE + 0.2, 7],
			);
		makeRoom(desktopRows, 0, desktopStep, null, LEAVE);
		makeRoom(handsetRows, 0, handsetStep, null, LEAVE);
		makeRoom(browserRows, 2, browserStep, null, LEAVE);
		film
			.set(card, { o: 1, c: [0, 0, 0, 0, 0] })
			.to(card, LEAVE, LEAVE + 0.22, { o: 0 }, LINEAR);
		for (const x of all(".device-card .hero, .device-card .foot-line", handset))
			film.set(x, { o: 1, y: 0 });
		film
			.set(star, { o: 0, s: 1 })
			.steps(
				(v) => starButton.classList.toggle("star-button", v),
				[0, false],
				[TAP, true],
			);
		const buttonStar = one("svg", starButton);
		film
			.set(buttonStar, { s: 1 })
			.to(buttonStar, TAP, TAP + 0.12, { s: 1.5 }, GLIDE)
			.to(buttonStar, TAP + 0.12, TAP + 0.5, { s: 1 }, SETTLE);
		film
			.to(spark, TAP, TAP, { x: sx - ux, y: sy - uy, z: gap + 4, s: 1, o: 1 })
			.to(
				spark,
				TAP + 0.05,
				TAP + 0.16 + FLIGHT,
				{ x: zx - ux, y: zy - uy },
				FLY,
			)
			.to(
				spark,
				TAP + 0.05,
				TAP + 0.16 + FLIGHT * 0.45,
				{ z: phone ? 170 : 300, s: 2.1, rz: -80 },
				GLIDE,
			)
			.to(
				spark,
				TAP + 0.16 + FLIGHT * 0.45,
				ARRIVE,
				{ z: 4, s: 0.8, rz: -144 },
				FLY,
			)
			.cut(spark, ARRIVE, 0)
			.cut(star, ARRIVE - 0.01, 1)
			.to(star, ARRIVE, ARRIVE + 0.12, { s: 1.7 }, GLIDE)
			.to(star, ARRIVE + 0.12, ARRIVE + 0.5, { s: 1 }, SETTLE);
		film
			.to(
				handset,
				START + 0.1,
				START + 1,
				{ z: gap, ry: phone ? -8 : -12 },
				GLIDE,
			)
			.to(handset, BACK, BACK + 1.1, { z: 0, ry: 0 }, GLIDE)
			.to(desktop, TAP, TAP + 0.8, { ry: phone ? 5 : 9 }, GLIDE)
			.to(desktop, BACK, BACK + 1.1, { ry: 0 }, GLIDE);
		if (phone)
			film
				.to(pointer, START + 0.3, START + 0.3, {
					x: sx,
					y: sy,
					z: gap + 6,
					s: 1.5,
				})
				.to(pointer, TAP - 0.2, TAP - 0.02, { o: 1, s: 1 })
				.to(pointer, TAP + 0.08, TAP + 0.36, { o: 0, s: 1.35 });
		else
			film
				.to(pointer, START, START, { x: sx + 160, y: sy + 210, z: gap + 20 })
				.to(pointer, START + 0.3, START + 0.5, { o: 1 }, LINEAR)
				.to(pointer, START + 0.3, TAP - 0.1, { x: sx + 2, y: sy + 3 }, GLIDE)
				.to(pointer, TAP - 0.06, TAP, { s: 0.86 }, LINEAR)
				.to(pointer, TAP + 0.03, TAP + 0.3, { s: 1 }, SETTLE)
				.to(pointer, TAP + 0.4, TAP + 0.7, { o: 0 }, LINEAR);
		const near = phone ? 1.25 : Math.min(1.9, innerWidth / 760);
		camera.move(
			START,
			TAP - 0.1,
			{
				px: sx - (phone ? 40 : 60),
				py: sy + 120,
				m: near,
				rx: 10,
				ry: -16,
				rz: 1.4,
			},
			SLIDE,
		);
		camera.move(
			TAP + 0.05,
			ARRIVE + 0.05,
			{
				px: zx + (phone ? 30 : 60),
				py: zy + 70,
				m: near * 1.06,
				rx: 7,
				ry: 18,
				rz: -1.6,
			},
			FLY,
		);
		camera.move(
			ARRIVE,
			BACK + 0.1,
			{
				px: zx + (phone ? 20 : 40),
				py: zy + 66,
				m: near * 1.1,
				rx: 6,
				ry: 13,
				rz: -1,
			},
			DRIFT,
		);
		camera.move(BACK, BACK + 1.35, {}, SLIDE);
		film.rest = LEAVE - 0.02;
		film.duration = LEAVE + 0.65;
	}
};

export const roles: Role[] = [
	{
		name: "devices",
		el: maybe("#devices-stage"),
		build: devices,
		threshold: 0.4,
		laps: 2,
		leans: () => ({ max: 0, follows: 1.5 }),
	},
];
