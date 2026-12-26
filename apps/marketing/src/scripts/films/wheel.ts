import { all, maybe, one, phoneQuery, reducedMotion } from "../site";
import {
	bezier,
	type Film,
	LINEAR,
	mix,
	type Role,
	round,
	SLIDE,
} from "./film";

// A wheel full of items. Exactly one stands in front, with the people who see it. It turns by itself. Every row has its
// own perspective and nothing is nested, so every browser draws it alike.
const wheel = (film: Film) => {
	const el = film.el;
	const rows = all(".wheel-row", el);
	const count = rows.length;
	const phone = phoneQuery.matches;
	const RADIUS = phone ? 215 : 350;
	const ANGLE = phone ? 27 : 23;
	const PERSPECTIVE = phone ? 900 : 1500;
	const ARRIVE = 1.7;
	const HOLD = phone ? 1.75 : 1.85;
	const TURN = 0.95;
	const BEAT = HOLD + TURN;
	const TURNING = bezier(0.6, 0, 0.14, 1);
	const COMING = bezier(0.12, 0.62, 0.14, 1);
	const FAN = bezier(0.3, 1.35, 0.5, 1);
	// Where the wheel stands, in rows. At the start it swings in from full speed.
	const position = (t: number) => {
		if (t < ARRIVE) return mix(-5.4, 0, COMING(t / ARRIVE));
		const beats = Math.floor((t - ARRIVE) / BEAT);
		const left = t - ARRIVE - beats * BEAT;
		return beats + (left > HOLD ? TURNING((left - HOLD) / TURN) : 0);
	};
	const parts = rows.map((z) => ({
		row: z,
		avatars: all(".avatar", z),
		viewers: one(".viewers", z),
		/** Undefined until the first picture. */
		isVisible: undefined as boolean | undefined,
	}));
	const spread = one(".avatar", rows[0]).offsetWidth * 0.8;
	film.eachFrame((t) => {
		const s = position(t);
		for (const [i, part] of parts.entries()) {
			const { row: z, avatars: k, viewers: w } = part;
			let d = (((i - s) % count) + count) % count;
			if (d > count / 2) d -= count;
			const a = d * ANGLE;
			const r = (a * Math.PI) / 180;
			const near = Math.max(0, 1 - Math.abs(d));
			const visible = Math.abs(a) < 84;
			if (part.isVisible !== visible) {
				z.style.visibility = visible ? "visible" : "hidden";
				part.isVisible = visible;
			}
			if (!visible) continue;
			z.style.transform = `perspective(${PERSPECTIVE}px) translate3d(0,${round(Math.sin(r) * RADIUS)}px,${round((Math.cos(r) - 1) * RADIUS)}px) rotateX(${round(-a)}deg)`;
			const opacity =
				near > 0
					? mix(0.4, 1, near * near * (3 - 2 * near))
					: Math.max(0, 0.4 * (1 - (Math.abs(d) - 1) / 2.2));
			z.style.opacity = String(round(opacity));
			// The avatars lie on top of each other and fan out as soon as their row arrives in front.
			const x = LINEAR((near - 0.55) / 0.45);
			const e = FAN(x);
			for (const [j, b] of k.entries()) {
				b.style.transform = `translateX(${round(-(k.length - 1 - j) * spread * mix(0.2, 1, e))}px)`;
			}
			w.style.opacity = String(round(LINEAR((near - 0.72) / 0.28)));
			w.style.transform = `translateX(${round(-(k.length - 1) * spread * mix(0.2, 1, e) + 14 * (1 - x))}px)`;
		}
	});
	const band = one(".band", el);
	film
		.set(band, { o: 0, sx: 0.94 })
		.to(band, ARRIVE * 0.45, ARRIVE * 0.8, { o: 1 }, LINEAR)
		.to(band, ARRIVE * 0.45, ARRIVE + 0.1, { sx: 1 }, SLIDE);
	film.loopFrom = ARRIVE;
	film.rest = ARRIVE + count * BEAT - 0.001;
	film.duration = film.rest + 0.002;
	if (reducedMotion.matches) film.rest = ARRIVE + 0.1;
};

export const roles: Role[] = [
	{
		name: "wheel",
		el: maybe("#wheel"),
		build: wheel,
		threshold: 0.35,
		pause: 40,
	},
];
