import { isPaused, maybe, reducedMotion } from "../site";
import { Film, type Lean, type Role, round } from "./film";

// Decides which film plays. It starts when it is in view, rests on its final picture, and after a pause it goes on if
// somebody is still looking.

const films: Film[] = [];
const isOff = () => reducedMotion.matches || isPaused();
let isRunning = false;
let lastFrame = 0;

/** One main thing per screen: films of the same queue wait for each other. */
const onStage = new Map<string, Film>();
const hasToWait = (film: Film, t: number) => {
	if (!film.queue) return false;
	const other = onStage.get(film.queue);
	if (other && other !== film && other.state === "playing" && other.inView)
		return t >= film.headStart;
	onStage.set(film.queue, film);
	return false;
};

/** Moves a film on. Says whether it needs another picture. */
const advance = (film: Film, seconds: number) => {
	if (film.state !== "playing" || !film.inView) return false;
	const t = film.t + seconds;
	if (hasToWait(film, t)) return true;
	if (film.t < film.rest && t >= film.rest) {
		film.finish();
		if (film.loopFrom !== null) pause(film);
		return false;
	}
	if (t < film.duration) {
		film.draw(t);
		return true;
	}
	if (film.loopFrom === null) {
		film.finish();
		return false;
	}
	if (film.laps > 1) {
		film.lap = (film.lap + 1) % film.laps;
		film.t = film.loopFrom;
		film.rebuild();
	} else film.draw(film.loopFrom);
	return true;
};
const frame = () => {
	const now = performance.now();
	const seconds = Math.min(0.1, (now - lastFrame) / 1000);
	lastFrame = now;
	let goesOn = false;
	for (const film of films) if (advance(film, seconds)) goesOn = true;
	if (lean(seconds)) goesOn = true;
	if (goesOn) requestAnimationFrame(frame);
	else isRunning = false;
};
const run = () => {
	if (isRunning) return;
	isRunning = true;
	lastFrame = performance.now();
	requestAnimationFrame(frame);
};

const goOn = (film: Film) => {
	if (film.state !== "resting" || isOff()) return;
	film.isDue = !film.inView || film.ratio < film.replayAt;
	if (film.isDue) return;
	film.state = "playing";
	film.t = film.rest;
	start(film);
};
const pause = (film: Film) => {
	clearTimeout(film.timer);
	film.timer = setTimeout(goOn, film.pause, film);
};
const start = (film: Film) => {
	if (isOff()) {
		if (film.state !== "resting") film.finish();
		return;
	}
	if (film.state === "waiting") film.state = "playing";
	if (film.state !== "playing") return;
	film.el.classList.add("filming");
	run();
};

// Leaning: a stage lies back a little, stands up as you scroll and quietly follows the pointer.

interface Leaning extends Required<Lean> {
	tilt: HTMLElement;
	rx: number;
	ry: number;
	inView: boolean;
}
const leaning = new Map<HTMLElement, Leaning>();
const pointer = { x: 0, y: 0 };
const lean = (seconds: number) => {
	let moved = false;
	for (const [el, stage] of leaning) {
		if (!stage.inView) continue;
		const box = el.getBoundingClientRect();
		const below = box.top + box.height / 2 - innerHeight / 2;
		const share = Math.max(0, Math.min(1, below / stage.over));
		const target = isOff()
			? { rx: 0, ry: 0 }
			: {
					rx: stage.max * share - pointer.y * stage.follows,
					ry: pointer.x * stage.follows * 1.4,
				};
		for (const axis of ["rx", "ry"] as const) {
			const left = target[axis] - stage[axis];
			if (Math.abs(left) <= 0.004) continue;
			stage[axis] += left * (1 - Math.exp(-seconds * 7));
			moved = true;
		}
		stage.tilt.style.transform =
			Math.abs(stage.rx) + Math.abs(stage.ry) < 0.01
				? "none"
				: `rotateX(${round(stage.rx)}deg) rotateY(${round(stage.ry)}deg)`;
	}
	return moved;
};

const stages = new IntersectionObserver(
	(entries) => {
		for (const entry of entries)
			for (const film of films) {
				if (film.el !== entry.target) continue;
				film.ratio = entry.intersectionRatio;
				film.inView = entry.isIntersecting && film.ratio >= film.threshold;
				const stage = leaning.get(film.el);
				if (stage) stage.inView = entry.isIntersecting;
				if (!film.inView) continue;
				if (film.isDue) pause(film);
				start(film);
			}
	},
	{ threshold: [0, 0.1, 0.2, 0.35, 0.5, 0.75] },
);

const isShown = (role: Role): role is Role & { el: HTMLElement } =>
	Boolean(role.el?.offsetWidth);

export const direct = (roles: Role[]) => {
	for (const role of roles.filter(isShown)) {
		const film = new Film(role);
		film.size = [film.el.clientWidth, film.el.clientHeight];
		films.push(film);
		const tilt = maybe(".tilt", film.el);
		if (role.leans && tilt) {
			const leans = { over: 400, ...role.leans() };
			const start = { rx: leans.max, ry: 0, inView: true };
			leaning.set(film.el, { ...leans, ...start, tilt });
		}
	}
	lean(10);
	// For pictures: with ?hold in the address nothing plays, and `films` can draw any moment.
	if (new URLSearchParams(location.search).has("hold"))
		Object.assign(window, { films });
	else for (const film of films) stages.observe(film.el);

	window.addEventListener("scroll", run, { passive: true });
	if (matchMedia("(hover: hover)").matches)
		window.addEventListener(
			"pointermove",
			(e) => {
				pointer.x = (e.clientX / innerWidth) * 2 - 1;
				pointer.y = (e.clientY / innerHeight) * 2 - 1;
				if (!isOff()) run();
			},
			{ passive: true },
		);
	// Only a stage that really changes is measured anew. The bar of a browser on a phone changes nothing.
	window.addEventListener("resize", () => {
		for (const film of films) {
			const size = [film.el.clientWidth, film.el.clientHeight];
			if (!size[0] || size.every((x, i) => x === film.size[i])) continue;
			film.size = size;
			film.rebuild();
		}
	});
	window.addEventListener("motionchange", () => {
		for (const film of films) {
			if (isOff()) film.finish();
			else if (film.loopFrom !== null) goOn(film);
		}
	});
};

/** For small scenes beside a film: whether it is playing in view right now. */
export const isPlaying = (name: string) =>
	films.some((f) => f.name === name && f.state === "playing" && f.inView);
