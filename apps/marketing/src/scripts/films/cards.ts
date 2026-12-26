import { all, reducedMotion } from "../site";
import { bezier, type Role, round } from "./film";

// Cards lie tilted back a little and stand up as soon as they are in view. They lean towards the pointer.

export const roles: Role[] = all(".bento > .card").map((card, i) => ({
	name: `card ${i}`,
	el: card,
	threshold: 0.1,
	build: (film) => {
		const start = 0.04 * (i % 3);
		card.style.transformOrigin = "50% 100%";
		film
			.set(card, { rx: 17, y: 34, z: -50 })
			.to(
				card,
				start,
				start + 0.95,
				{ rx: 0, y: 0, z: 0 },
				bezier(0.25, 0.35, 0.1, 1),
			);
	},
}));

if (matchMedia("(hover: hover)").matches && !reducedMotion.matches)
	for (const card of all(".card")) {
		card.addEventListener("pointermove", (e) => {
			if (e.pointerType !== "mouse") return;
			const box = card.getBoundingClientRect();
			const x = ((e.clientX - box.left) / box.width) * 2 - 1;
			const y = ((e.clientY - box.top) / box.height) * 2 - 1;
			const distance = Math.hypot(x, y);
			card.style.rotate =
				distance < 0.02
					? ""
					: `${round(-y)} ${round(x)} 0 ${round(Math.min(1.4, distance) * 1.5)}deg`;
		});
		card.addEventListener("pointerleave", () => {
			card.style.rotate = "";
		});
	}
