import { all, isPaused, one, reducedMotion } from "./site";

// The answer unfolds below its question, and everything further down glides along. Only transform and clip-path move.

/** Everything on the page that stands below an element. */
const followersOf = (el: Element) => {
	const followers: Element[] = [];
	for (
		let parent: Element | null = el;
		parent && parent !== document.body;
		parent = parent.parentElement
	)
		for (
			let next = parent.nextElementSibling;
			next;
			next = next.nextElementSibling
		)
			if (next instanceof HTMLElement && next.offsetParent)
				followers.push(next);
	return followers;
};

for (const question of all<HTMLDetailsElement>(".faq details")) {
	const answer = one("p", question);
	let running: Animation[] = [];

	one("summary", question).addEventListener("click", async (e) => {
		if (reducedMotion.matches || isPaused()) return;
		e.preventDefault();
		for (const animation of running) animation.cancel();
		const opens = !question.open;
		if (opens) question.open = true;
		question.classList.toggle("closing", !opens);

		const height = answer.offsetHeight;
		const timing: KeyframeAnimationOptions = {
			duration: opens ? 520 : 380,
			easing: opens
				? "cubic-bezier(0.3, 0.1, 0.1, 1)"
				: "cubic-bezier(0.45, 0, 0.2, 1)",
			fill: "both",
		};
		const play = (el: Element, closed: Keyframe, open: Keyframe) =>
			el.animate(opens ? [closed, open] : [open, closed], timing);
		const mine = [
			play(
				answer,
				{
					transform: "perspective(900px) rotateX(-34deg)",
					clipPath: "inset(0 0 100% 0)",
					opacity: 0.2,
				},
				{
					transform: "perspective(900px) rotateX(0deg)",
					clipPath: "inset(0 0 0% 0)",
					opacity: 1,
				},
			),
			play(
				question,
				{ clipPath: `inset(0 0 ${height}px 0)` },
				{ clipPath: "inset(0 0 0px 0)" },
			),
			...followersOf(question).map((el) =>
				play(
					el,
					{ transform: `translateY(${-height}px)` },
					{ transform: "none" },
				),
			),
		];
		running = mine;
		try {
			await Promise.all(mine.map((animation) => animation.finished));
		} catch {
			return; // Clicked again in between.
		}
		if (!opens) question.open = false;
		question.classList.remove("closing");
		for (const animation of mine) animation.cancel();
		running = [];
	});
}
