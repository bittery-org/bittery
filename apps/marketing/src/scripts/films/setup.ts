import { all, maybe, one, phoneQuery } from "../site";
import {
	addCamera,
	type Film,
	GLIDE,
	LINEAR,
	measureIn,
	type Role,
	SETTLE,
	SLIDE,
	withoutMotion,
} from "./film";

// The lines are those of the real installer. The camera reads along until the address of the server stands there.
const setup = (film: Film) => {
	// The rest already stands there, invisible, so nothing wraps while it is typed.
	const el = film.el;
	const phone = phoneQuery.matches;
	const width = el.clientWidth;
	const height = el.clientHeight;
	const frame = one(".film-window", el);
	const lines = all(".term-line", el);
	const caret = one(".caret", el);
	for (const answer of all(".typed", el)) {
		const text = answer.textContent ?? "";
		answer.innerHTML = '<span></span><span class="untyped"></span>';
		one(".untyped", answer).textContent = phone
			? text.replace(/(?<=[a-z])\//g, "/\u200b")
			: text;
	}
	const boxes = withoutMotion(el, () => {
		const o = measureIn(frame, width);
		return {
			lines: lines.map(o),
			answers: lines.map((z) => {
				const x = maybe(".typed", z);
				return x && o(x);
			}),
		};
	});
	const camera = addCamera(film, one(".world", el), {
		x: width / 2,
		y: height / 2,
	});
	const lineHeight = boxes.lines[1].h;
	let time = 0.5;
	film.set(caret, { o: 1, x: boxes.answers[0]?.x, y: boxes.lines[0].y });
	const when: number[] = [];
	const caretTo = (i: number, a: number) => {
		const answer = boxes.answers[i];
		film.to(caret, a, a, {
			x: answer?.x ?? boxes.lines[i].x,
			y: answer
				? answer.y - (lineHeight - Math.min(lineHeight, answer.h)) / 2
				: boxes.lines[i].y,
		});
	};
	for (const [i, z] of lines.entries()) {
		const w = maybe(".typed", z);
		const pause = +(z.dataset.wait ?? 0.12);
		time += pause;
		when[i] = time;
		film.set(z, { o: i ? 0 : 1 });
		if (i) film.cut(z, time, 1);
		const answerBox = boxes.answers[i];
		if (w && answerBox) {
			const [shown, untyped] = all("span", w);
			const s = w.textContent ?? "";
			const n = s.length;
			const perLetter = i ? Math.min(0.055, 0.8 / n) : 0.011;
			const letterWidth = answerBox.w / n;
			caretTo(i, time);
			time += i ? 0.3 : 0.15;
			const from = time;
			film.steps(
				(v) => {
					shown.textContent = s.slice(0, v);
					untyped.textContent = s.slice(v);
				},
				...Array.from({ length: n + 1 }, (_, k): [number, number] => [
					k ? from + k * perLetter : 0,
					k,
				]),
			);
			if (answerBox.h < lineHeight * 1.6)
				film.to(
					caret,
					from,
					from + n * perLetter,
					{ x: answerBox.x + n * letterWidth + 2 },
					LINEAR,
				);
			else film.cut(caret, from, 0).cut(caret, from + n * perLetter, 1);
			time += n * perLetter + 0.22;
		} else
			film.to(caret, time, time, {
				x: boxes.lines[i].x,
				y: boxes.lines[i].y + boxes.lines[i].h,
			});
	}
	const finished = time + 0.3;
	const addressLine = lines.findIndex((z) => z.classList.contains("adr"));
	const secret = one(".secret-part", lines[addressLine]);
	film
		.set(secret, { s: 1 })
		.to(
			secret,
			when[addressLine] + 0.25,
			when[addressLine] + 0.4,
			{ s: 1.08 },
			GLIDE,
		)
		.to(
			secret,
			when[addressLine] + 0.4,
			when[addressLine] + 0.8,
			{ s: 1 },
			SETTLE,
		);
	film.cut(caret, finished, 0);
	// As close as the longest answer still fits.
	const questions = lines
		.map((z, i) => (maybe(".typed", z) && i ? i : -1))
		.filter((i) => i > 0);
	const lastQuestion = questions[questions.length - 1];
	const zoom = phone
		? 1.2
		: Math.min(
				1.42,
				width /
					(Math.max(...boxes.answers.slice(1).map((x) => (x ? x.x + x.w : 0))) +
						46),
			);
	const viewOf = (i: number) => ({
		px: width / 2 / zoom + (phone ? 2 : -16),
		py: boxes.lines[i].y + boxes.lines[i].h / 2,
	});
	camera.move(
		0.35,
		when[questions[0]] + 0.1,
		{ ...viewOf(questions[0]), m: zoom, rx: 7, ry: phone ? 5 : 10, rz: -0.8 },
		SLIDE,
	);
	camera.move(
		when[questions[0]] + 0.6,
		when[questions[1]] + 0.1,
		{
			...viewOf(questions[1]),
			m: zoom * 1.03,
			rx: 6,
			ry: phone ? 3 : 6,
			rz: -0.5,
		},
		GLIDE,
	);
	camera.move(
		when[questions[1]] + 0.5,
		when[lastQuestion] + 0.2,
		{
			...viewOf(lastQuestion),
			m: zoom * 1.03,
			rx: 6,
			ry: phone ? 2 : 3,
			rz: -0.2,
		},
		GLIDE,
	);
	camera.move(
		when[lastQuestion] + 0.7,
		when[addressLine] + 0.5,
		{
			...viewOf(addressLine),
			m: zoom * (phone ? 1 : 1.04),
			rx: 3,
			ry: phone ? -3 : -7,
			rz: 0.5,
		},
		SLIDE,
	);
	camera.move(finished + 0.5, finished + 1.8, {}, SLIDE);
	film.loopFrom = 0;
	film.rest = finished + 1.85;
	film.duration = film.rest + 0.3;
	for (const z of lines.slice(1))
		film.to(z, film.rest + 0.02, film.rest + 0.2, { o: 0 }, LINEAR);
};

export const roles: Role[] = [
	{
		name: "setup",
		el: maybe("#terminal"),
		build: setup,
		threshold: 0.45,
		pause: 9000,
		leans: () => ({ max: 9, over: 380, follows: 1 }),
	},
];
