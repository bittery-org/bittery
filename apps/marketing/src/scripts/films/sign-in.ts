import { all, maybe, one, phoneQuery, t } from "../site";
import {
	addCamera,
	type Box,
	bezier,
	childOf,
	DRIFT,
	type Film,
	GLIDE,
	GROW,
	LINEAR,
	measureIn,
	type Role,
	SETTLE,
	VANISH,
	withoutMotion,
} from "./film";

// A page that turns: reluctant at first, then over the edge with a swing.
const FLIP = bezier(0.55, 0, 0.35, 1);
const signIn = (film: Film) => {
	// Second lap: the family account has a passkey. One choice, and Lena is in, without a password or a code.
	const passkey = film.lap === 1;
	const account = passkey
		? t("family@brandt.example", "familie@brandt.example")
		: "lena@brandt.example";
	const el = film.el;
	const phone = phoneQuery.matches;
	const width = el.clientWidth;
	const height = el.clientHeight;
	const frame = one(".film-window", el);
	const site = one(".website", el);
	const [page1, page2, page3] = [1, 2, 3].map((zoom) =>
		one(`.page${zoom}`, el),
	);
	const inside = one(".website-inside", el);
	const list = one(".ls", el);
	const logins = all(".ln", list);
	const arrival = one(".arrival", el);
	const path = one("#path");
	const chosen = logins[passkey ? 1 : 0];
	const lastPage = passkey ? page1 : page3;
	one(".value", page1).textContent = one("header span", inside).textContent =
		account;
	const digits = one(".code-digits", page3);
	if (!maybe("b", digits))
		digits.innerHTML = [..."704962"].map((z) => `<b><i>${z}</i></b>`).join("");
	for (const l of logins) {
		if (!maybe(".choice", l))
			l.insertAdjacentHTML("afterbegin", '<i class="choice"></i>');
	}
	const boxes = withoutMotion(el, () => {
		const o = measureIn(frame, width);
		const m = new Map();
		for (const x of [
			page1,
			site,
			inside,
			list,
			arrival,
			one(".website-field", page1),
			one(".website-end b", page1),
			...logins,
			one(".tx b", chosen),
			one(".value", page1),
			one("header img", inside),
			one("header b", inside),
			one(".website-name", page3),
			one(".website-name img", page3),
			one(".sg", page2),
			...all(".value i", page2),
		])
			m.set(x, o(x));
		return m;
	});
	const boxOf = (x: Element) => boxes.get(x) as Box;
	const camera = addCamera(film, one(".world", el), {
		x: width / 2,
		y: height / 2,
	});
	const field = boxOf(one(".website-field", page1));
	const button = boxOf(one(".website-end b", page1));
	const card = boxOf(page1);
	const firstBox = boxOf(logins[0]);
	const listBox = boxOf(list);
	const cardScale = card.w / page1.offsetWidth;
	film.eachFrame(() => el.classList.toggle("close-up", film.zoom > 1.012));

	// A. The window stands up, and the item from above lands as the first row of the choices.
	const LANDED = 1.5;
	const START = 2.5;
	film
		.set(
			frame,
			phone
				? { rx: 40, y: 40, z: -90, rz: 0 }
				: { rx: 44, y: 30, z: -130, rz: -5 },
		)
		.to(frame, 0, 1.45, { rx: 0, y: 0, z: 0, rz: 0 }, bezier(0.3, 0, 0.1, 1));
	const choices = one(".choices", el);
	film
		.set(choices, { z: 30 })
		.set(page1, { z: phone ? 70 : 110 })
		.to(page1, 0, 1.05, { z: 14 }, bezier(0.45, 0, 0.1, 1));
	const arrivalBox = boxOf(arrival);
	const landX = firstBox.x + firstBox.w / 2 - arrivalBox.w / 2;
	const landY = firstBox.y + firstBox.h / 2 - arrivalBox.h / 2;
	film
		.set(arrival, {
			x: landX + (phone ? 0 : 170),
			y: landY - (phone ? 170 : -34),
			z: phone ? 64 : 430,
			rx: 14,
			ry: phone ? -6 : -18,
			rz: phone ? -5 : -4,
			o: 0,
		})
		.to(arrival, 0.28, 0.5, { o: 1 }, LINEAR)
		.to(arrival, 0.28, LANDED, { z: 36 }, bezier(0.7, 0, 0.3, 1))
		.to(
			arrival,
			0.28,
			LANDED - 0.05,
			{ x: landX, y: landY, rx: 0, ry: 0, rz: 0 },
			bezier(0.6, 0, 0.12, 1),
		)
		.to(arrival, LANDED, LANDED + 0.1, { o: 0 }, LINEAR);
	for (const x of all(":scope > *", arrival))
		film.set(x, { o: 1 }).to(x, LANDED - 0.05, LANDED + 0.05, { o: 0 }, LINEAR);
	// The lower edge of the choices moves along.
	const hem = childOf(list.parentElement as HTMLElement, "i", "hem");
	hem.style.top = `${listBox.h / cardScale - 24}px`;
	film.set(hem, { o: 0, y: 0 });
	const unfold = (a: number, z = a) => {
		const h = (firstBox.y + firstBox.h - listBox.y) / cardScale + 4;
		film
			.to(list, z, z, {
				o: 1,
				y: 0,
				c: [-1, -1, listBox.h / cardScale - h, -1, 15],
			})
			.to(list, a, a + 0.62, { c: [-1, -1, 9, -1, 15] }, GROW)
			.to(list, a + 0.62, a + 0.62, { c: [-40, -40, -60, -40, 14] });
		film
			.to(hem, z, z, { o: 1, y: h - listBox.h / cardScale })
			.to(hem, a, a + 0.62, { y: 0 }, GROW)
			.to(hem, a + 0.63, a + 0.63, { o: 0 });
		for (const [i, l] of [...logins.slice(1), one(".base", list)].entries())
			film
				.to(l, z, z, { y: -10, o: 0 })
				.to(l, a + 0.06 + i * 0.05, a + 0.6 + i * 0.05, { y: 0 })
				.to(l, a + 0.06 + i * 0.05, a + 0.3 + i * 0.05, { o: 1 }, LINEAR);
	};
	film
		.set(list, { o: 0, y: 0, c: [-40, -40, -60, -40, 14] })
		.cut(list, LANDED - 0.02, 1);
	unfold(LANDED + 0.12, LANDED - 0.03);
	const markOf = (l: HTMLElement) => one(".choice", l);
	for (const w of logins.map(markOf)) film.set(w, { o: 0 });

	// B. Choose: the address glides from the list into the field.
	const PICK = START + 1.15;
	const NEXT1 = PICK + (phone ? 1.5 : 1.35);
	const NEXT2 = NEXT1 + (phone ? 2.05 : 1.8);
	const NEXT3 = passkey ? PICK + 1.2 : NEXT2 + (phone ? 1.95 : 1.75);
	const LEAVE = NEXT3 + 3.6;
	const mark = markOf(chosen);
	const END = LEAVE + 1.3;
	film.loopFrom = START;
	film
		.to(mark, PICK - 0.34, PICK - 0.2, { o: 1 }, LINEAR)
		.to(mark, PICK + 0.5, PICK + 0.5, { o: 0 });
	const address = one(".tx b", chosen);
	const value = one(".value", page1);
	const addressBox = boxOf(address);
	const valueBox = boxOf(value);
	const textScale =
		Number.parseFloat(getComputedStyle(address).fontSize) /
		Number.parseFloat(getComputedStyle(value).fontSize);
	const flying = childOf(choices, "span", "flying-text");
	flying.textContent = value.textContent;
	flying.style.left = `${(valueBox.x - card.x) / cardScale}px`;
	flying.style.top = `${(valueBox.y - card.y) / cardScale}px`;
	flying.style.height = flying.style.lineHeight = `${valueBox.h / cardScale}px`;
	film
		.set(flying, { o: 0, z: 6 })
		.to(flying, PICK, PICK, {
			o: 1,
			x: (addressBox.x - valueBox.x) / cardScale,
			y:
				(addressBox.y + addressBox.h / 2 - valueBox.y - valueBox.h / 2) /
				cardScale,
			s: textScale,
		})
		.to(
			flying,
			PICK + 0.02,
			PICK + 0.62,
			{ x: 0, y: 0, s: 1 },
			bezier(0.5, 0, 0.15, 1),
		)
		.to(flying, PICK + 0.02, PICK + 0.3, { z: 34 }, GLIDE)
		.to(flying, PICK + 0.3, PICK + 0.62, { z: -15 }, GLIDE)
		.cut(flying, PICK + 0.64, 0)
		.set(value, { o: 0 })
		.cut(value, PICK + 0.64, 1)
		.set(address, { o: 1 })
		.cut(address, PICK, 0);
	film
		.to(list, PICK + 0.05, PICK + 0.05, { c: [-1, -1, -1, -1, 15] })
		.to(
			list,
			PICK + 0.05,
			PICK + 0.46,
			{ c: [-1, -1, listBox.h / cardScale - 4, -1, 15], y: -10 },
			bezier(0.6, 0, 0.5, 1),
		)
		.to(hem, PICK + 0.05, PICK + 0.05, { o: 1, y: 0 })
		.to(
			hem,
			PICK + 0.05,
			PICK + 0.46,
			{ y: 14 - listBox.h / cardScale },
			bezier(0.6, 0, 0.5, 1),
		)
		.to(hem, PICK + 0.3, PICK + 0.42, { o: 0 }, LINEAR)
		.to(list, PICK + 0.3, PICK + 0.42, { o: 0 }, LINEAR);
	film.cut(address, PICK + 0.7, 1);
	const fillSign = (b: HTMLElement, a: number, reset: number) => {
		const s = one(".sg", b);
		const [m, h] = [one(".mark", s), one(".i", s)];
		film
			.set(m, { o: 1, s: 1 })
			.set(h, { o: 0, s: 0.4 })
			.to(s, a - 0.16, a, { s: 1.22 }, GLIDE)
			.to(s, a, a + 0.4, { s: 1 }, SETTLE)
			.to(m, a - 0.06, a + 0.06, { o: 0, s: 0.6 }, LINEAR)
			.to(h, a, a + 0.1, { o: 1 }, LINEAR)
			.to(h, a, a + 0.36, { s: 1 }, SETTLE)
			.to(m, reset, reset, { o: 1, s: 1 })
			.to(h, reset, reset, { o: 0, s: 0.4 });
	};
	fillSign(page1, PICK + 0.6, LEAVE);

	// C. Continue: the page lifts at its lower edge and flips over the upper one. The next page lies below it already.
	const press = (b: HTMLElement, a: number) =>
		film
			.to(one(".website-end b", b), a - 0.07, a, { s: 0.95 }, LINEAR)
			.to(one(".website-end b", b), a + 0.03, a + 0.3, { s: 1 }, SETTLE);
	const flipPage = (b: HTMLElement, below: HTMLElement, a: number) => {
		const d = 0.95;
		const s = one(".shade", b);
		const u = one(".shade", below);
		film
			.to(b, a, a + d, { rx: 118 }, FLIP)
			.to(b, a, a + 0.4, { z: phone ? 24 : 44 }, GLIDE)
			.cut(b, a + d, 0)
			.set(s, { o: 0 })
			.to(s, a + 0.1, a + d * 0.55, { o: 1 }, LINEAR)
			.set(u, { o: 1 })
			.to(u, a + 0.12, a + d * 0.8, { o: 0 }, LINEAR)
			.set(below, { s: 0.965, z: 2, o: 0 })
			.to(below, a, a, { o: 1 })
			.to(below, a + 0.06, a + d * 0.9, { s: 1, z: 14 }, GLIDE);
	};
	film.set(page1, { rx: 0, o: 1 }).set(page2, { rx: 0 });
	if (passkey) {
		film.set(page2, { o: 0 }).set(page3, { o: 0 });
		film.steps(
			(v) => {
				path.textContent = v;
			},
			[0, t("/login", "/login")],
			[NEXT3 + 0.15, t("/files", "/dateien")],
			[LEAVE + 0.2, t("/login", "/login")],
		);
	} else {
		press(page1, NEXT1);
		flipPage(page1, page2, NEXT1 + 0.04);
		press(page2, NEXT2);
		flipPage(page2, page3, NEXT2 + 0.04);
		const DOTS = NEXT1 + 0.66;
		const sign = boxOf(one(".sg", page2));
		const dots = all(".value i", page2);
		for (const [i, p] of dots.entries()) {
			const o = boxOf(p);
			const a = DOTS + i * 0.034;
			film
				.set(p, {
					o: 0,
					x: (sign.x + sign.w / 2 - o.x - o.w / 2) / cardScale,
					s: 0.5,
					sx: 1,
				})
				.to(p, a, a + 0.05, { o: 1 }, LINEAR)
				.to(p, a, a + 0.14, { sx: 2.6 }, LINEAR)
				.to(p, a + 0.14, a + 0.5, { sx: 1 })
				.to(p, a, a + 0.5, { x: 0, s: 1 }, bezier(0.2, 0.7, 0.2, 1));
		}
		fillSign(page2, DOTS + 0.02, LEAVE);
		const DIGITS = NEXT2 + 0.7;
		for (const [i, z] of all("b i", digits).entries())
			film
				.set(z, { yp: 105 })
				.to(z, DIGITS + i * 0.06, DIGITS + i * 0.06 + 0.6, { yp: 0 }, SETTLE);
		fillSign(page3, DIGITS + 0.02, LEAVE);
		film.steps(
			(v) => {
				path.textContent = v;
			},
			[0, t("/login", "/login")],
			[NEXT1 + 0.2, t("/password", "/passwort")],
			[NEXT2 + 0.2, t("/code", "/code")],
			[NEXT3 + 0.15, t("/files", "/dateien")],
			[LEAVE + 0.2, t("/login", "/login")],
		);
		press(page3, NEXT3);
	}

	// D. Signed in: the last page grows into the whole website.
	const siteBox = boxOf(site);
	const cardRadius = 20 * cardScale;
	const cardCut = [
		card.y - siteBox.y,
		siteBox.x + siteBox.w - card.x - card.w,
		siteBox.y + siteBox.h - card.y - card.h,
		card.x,
		cardRadius,
	];
	const GROW_TIME = 0.95;
	// It sinks only once the old page is gone.
	film
		.set(one(".shade", page1), { o: 0 })
		.set(inside, { o: 0, z: 20, c: cardCut })
		.to(inside, NEXT3 + 0.05, NEXT3 + 0.13, { o: 1 }, LINEAR)
		.to(
			inside,
			NEXT3 + 0.05,
			NEXT3 + 0.05 + GROW_TIME,
			{ c: [0, 0, 0, 0, 20] },
			GROW,
		)
		.to(inside, NEXT3 + 0.32, NEXT3 + 0.05 + GROW_TIME, { z: 1 }, GLIDE);
	for (const [x, q] of [
		[one("header img", inside), one(".website-name img", page3)],
		[one("header b", inside), one(".website-name", page3)],
	]) {
		const a = boxOf(x);
		const b = boxOf(q);
		const isImage = x.matches("img");
		x.style.transformOrigin = "0 50%";
		const s = isImage
			? b.w / a.w
			: (Number.parseFloat(getComputedStyle(q).fontSize) * cardScale) /
				Number.parseFloat(getComputedStyle(x).fontSize);
		film
			.set(x, {
				x: (isImage ? b.x : b.x + 40 * cardScale) - a.x,
				y: b.y + b.h / 2 - a.y - a.h / 2,
				s,
			})
			.to(
				x,
				NEXT3 + 0.05,
				NEXT3 + 0.05 + GROW_TIME,
				{ x: 0, y: 0, s: 1 },
				GROW,
			);
	}
	film
		.set(one("header", inside), { o: 0 })
		.to(one("header", inside), NEXT3 + 0.02, NEXT3 + 0.12, { o: 1 }, LINEAR);
	for (const [i, x] of [
		one("header span", inside),
		one("h4", inside),
		...all("li", inside),
	].entries()) {
		const a = NEXT3 + 0.08 + i * 0.045;
		film
			.set(x, { o: 0, y: i ? 70 : 0 })
			.to(x, a, a + 0.8, { y: 0 })
			.to(x, a, a + 0.25, { o: 1 }, LINEAR);
	}
	// The name never stands there twice.
	film.cut(lastPage, NEXT3 + 0.3, 0);
	const lastName = one(".website-name", lastPage);
	film
		.set(lastName, { o: 1 })
		.cut(lastName, NEXT3 + 0.05, 0)
		.cut(lastName, LEAVE - 0.01, 1);

	// E. And back to the sign-in.
	film
		.to(inside, LEAVE, LEAVE + 0.34, { o: 0 }, VANISH)
		.to(page1, LEAVE - 0.01, LEAVE - 0.01, { rx: 0, z: -190, o: 0 })
		.to(one(".shade", page1), LEAVE - 0.01, LEAVE - 0.01, { o: 0 })
		.to(value, LEAVE - 0.01, LEAVE - 0.01, { o: 0 })
		.to(page1, LEAVE + 0.12, LEAVE + 0.8, { z: 14 })
		.to(page1, LEAVE + 0.12, LEAVE + 0.34, { o: 1 }, LINEAR);
	unfold(LEAVE + 0.45);
	film
		.to(list, LEAVE + 0.44, LEAVE + 0.44, { o: 0 })
		.to(list, LEAVE + 0.45, LEAVE + 0.6, { o: 1 }, LINEAR);

	// The pointer.
	const pointer = one(phone ? ".finger" : ".pointer", el);
	for (const x of all(".finger, .pointer", el)) film.set(x, { o: 0 });
	const chosenBox = boxOf(chosen);
	const pickPoint = {
		x: chosenBox.x + chosenBox.w * (phone ? 0.42 : 0.5),
		y: chosenBox.y + chosenBox.h * 0.56,
	};
	const TAPS = passkey ? [PICK] : [PICK, NEXT1, NEXT2, NEXT3];
	const nextPoint = {
		x: button.x + button.w * 0.56,
		y: button.y + button.h * 0.58,
	};
	if (phone) {
		film.set(pointer, { ...pickPoint, z: 10, s: 1.5 });
		for (const k of TAPS) {
			const p = k === PICK ? pickPoint : nextPoint;
			film
				.to(pointer, k - 0.3, k - 0.3, { ...p, s: 1.5, o: 0 })
				.to(pointer, k - 0.2, k - 0.02, { o: 1, s: 1 })
				.to(pointer, k + 0.08, k + 0.36, { o: 0, s: 1.35 });
		}
	} else {
		film
			.set(pointer, { x: pickPoint.x + 330, y: pickPoint.y + 210, z: 60 })
			.to(pointer, PICK - 1, PICK - 0.75, { o: 1 }, LINEAR)
			.to(pointer, PICK - 1.05, PICK - 0.16, pickPoint, GLIDE);
		for (const k of TAPS)
			film
				.to(pointer, k - 0.07, k, { s: 0.86 }, LINEAR)
				.to(pointer, k + 0.03, k + 0.3, { s: 1 }, SETTLE);
		if (!passkey)
			film
				.to(pointer, PICK + 0.4, NEXT1 - 0.2, nextPoint, GLIDE)
				.to(
					pointer,
					NEXT1 + 0.3,
					NEXT2 - 0.35,
					{ x: nextPoint.x + 26, y: nextPoint.y + 34 },
					DRIFT,
				)
				.to(pointer, NEXT2 - 0.32, NEXT2 - 0.08, nextPoint, GLIDE)
				.to(
					pointer,
					NEXT2 + 0.3,
					NEXT3 - 0.35,
					{ x: nextPoint.x + 22, y: nextPoint.y + 30 },
					DRIFT,
				)
				.to(pointer, NEXT3 - 0.32, NEXT3 - 0.08, nextPoint, GLIDE);
		film
			.to(pointer, NEXT3 + 0.2, NEXT3 + 0.5, { o: 0 }, LINEAR)
			.to(pointer, LEAVE, LEAVE, {
				x: pickPoint.x + 330,
				y: pickPoint.y + 210,
			});
	}

	// The camera.
	const cardX = card.x + card.w / 2;
	const cardY = card.y + card.h * 0.5;
	const zoom = Math.min(1.36, (innerWidth * 0.86) / card.w);
	const TOWARD = bezier(0.5, 0, 0.12, 1);
	// On a phone the camera breathes: close where Bittery fills in, back when a page turns.
	if (phone) {
		const fieldY = field.y + field.h / 2;
		camera.move(
			START - 0.1,
			START + 0.95,
			{ px: cardX, py: fieldY + 74, m: 1.13, rx: 9, ry: 10, rz: -1 },
			TOWARD,
		);
		camera.move(
			START + 0.95,
			PICK,
			{ px: cardX, py: fieldY + 66, m: 1.16, rx: 8, ry: 6, rz: -0.6 },
			DRIFT,
		);
		camera.move(
			PICK + 0.05,
			PICK + 0.85,
			{
				px: field.x - 6 + width / 2 / (passkey ? 1.28 : 1.38),
				py: fieldY + 26,
				m: passkey ? 1.28 : 1.38,
				rx: 6,
				ry: -13,
				rz: 1,
			},
			TOWARD,
		);
		if (!passkey) {
			camera.move(
				NEXT1 - 0.55,
				NEXT1 + 0.05,
				{ px: cardX, py: cardY + 8, m: 0.9, rx: 15, ry: 0 },
				TOWARD,
			);
			camera.move(
				NEXT1 + 0.42,
				NEXT1 + 1.05,
				{
					px: field.x - 6 + width / 2 / 1.56,
					py: fieldY + 8,
					m: 1.56,
					rx: 7,
					ry: 15,
					rz: -1.4,
				},
				TOWARD,
			);
			camera.move(
				NEXT1 + 1.05,
				NEXT2 - 0.5,
				{
					px: field.x + 6 + width / 2 / 1.56,
					py: fieldY + 8,
					m: 1.58,
					rx: 5,
					ry: 8,
					rz: -0.8,
				},
				DRIFT,
			);
			camera.move(
				NEXT2 - 0.5,
				NEXT2 + 0.05,
				{ px: cardX, py: cardY + 8, m: 0.9, rx: 15, ry: 0 },
				TOWARD,
			);
			camera.move(
				NEXT2 + 0.45,
				NEXT2 + 1.05,
				{
					px: field.x - 6 + width / 2 / 2.05,
					py: fieldY,
					m: 2.05,
					rx: 6,
					ry: -14,
					rz: 1.4,
				},
				TOWARD,
			);
			camera.move(
				NEXT2 + 1.05,
				NEXT3 - 0.6,
				{
					px: field.x - 2 + width / 2 / 2.1,
					py: fieldY,
					m: 2.1,
					rx: 4,
					ry: -8,
					rz: 0.8,
				},
				DRIFT,
			);
			camera.move(
				NEXT3 - 0.6,
				NEXT3 - 0.04,
				{ px: cardX, py: cardY, m: 0.98, rx: 9, ry: 4 },
				TOWARD,
			);
		}
	} else {
		camera.move(START, START + 1.05, {
			px: cardX,
			py: field.y + 84,
			m: zoom * 0.95,
			rx: 5,
			ry: 11,
			rz: -1,
		});
		camera.move(
			START + 1.05,
			passkey ? PICK : NEXT1 - 0.1,
			{ px: cardX, py: field.y + 72, m: zoom, rx: 4, ry: 5, rz: -0.4 },
			DRIFT,
		);
		if (passkey)
			camera.move(
				PICK + 0.1,
				PICK + 1,
				{ px: cardX, py: field.y + 40, m: zoom * 1.22, rx: 5, ry: -12, rz: 1 },
				TOWARD,
			);
		else {
			camera.move(NEXT1 - 0.1, NEXT2 - 0.5, {
				px: cardX,
				py: cardY + 6,
				m: zoom * 1.1,
				rx: 7,
				ry: -10,
				rz: 0.8,
			});
			camera.move(
				NEXT2 - 0.5,
				NEXT3 - 0.1,
				{ px: cardX, py: cardY, m: zoom * 1.17, rx: 5, ry: 6, rz: -0.4 },
				DRIFT,
			);
		}
	}
	camera.move(NEXT3, NEXT3 + 1.15, {}, bezier(0.45, 0, 0.15, 1));
	film.rest = film.duration = END;
};

export const roles: Role[] = [
	{
		name: "sign-in",
		el: maybe("#signin-stage"),
		build: signIn,
		threshold: 0.35,
		laps: 2,
		leans: () => ({ max: 7, over: 420, follows: 1.1 }),
	},
];
