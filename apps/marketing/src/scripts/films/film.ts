import { all, maybe } from "../site";

// A film is a timeline that can be wound to any point: draw(t) sets everything for the moment t. So it can stop, go on
// and rest at the end, and every moment of it can be looked at.

// Curves --------------------------------------------------------------------

export type Curve = (x: number) => number;

/** A cubic Bézier curve as in CSS. */
export const bezier = (
	x1: number,
	y1: number,
	x2: number,
	y2: number,
): Curve => {
	const at = (a: number, b: number, t: number) =>
		((1 - 3 * b + 3 * a) * t + (3 * b - 6 * a)) * t * t + 3 * a * t;
	const slope = (a: number, b: number, t: number) =>
		3 * (1 - 3 * b + 3 * a) * t * t + 2 * (3 * b - 6 * a) * t + 3 * a;
	return (x) => {
		if (x <= 0) return 0;
		if (x >= 1) return 1;
		let low = 0;
		let high = 1;
		let t = x;
		// Newton's method, and halving where it would leave the interval.
		for (let i = 0; i < 14; i++) {
			const miss = at(x1, x2, t) - x;
			if (Math.abs(miss) < 1e-5) break;
			if (miss > 0) high = t;
			else low = t;
			const next = t - miss / slope(x1, x2, t);
			t = next > low && next < high ? next : (low + high) / 2;
		}
		return at(y1, y2, t);
	};
};

const clamp = (x: number) => Math.max(0, Math.min(1, x));
/** Arrives: close by quickly, then rolls out for long. */
export const LAND = bezier(0.16, 1, 0.3, 1);
/** The camera: heavy to start, stands cleanly. */
export const TRAVEL = bezier(0.66, 0, 0.18, 1);
/** The big swing at the beginning. */
export const SWING = bezier(0.5, 0, 0.1, 1);
/** A row grows into a card. */
export const GROW = bezier(0.4, 0, 0.1, 1);
/** Sets down, a touch beyond the target. */
export const SETTLE = bezier(0.3, 1.5, 0.5, 1);
/** Disappears, gaining speed. */
export const VANISH = bezier(0.5, 0, 0.9, 0.5);
/** From here to there. */
export const GLIDE = bezier(0.45, 0.05, 0.2, 1);
export const PUSH = bezier(0.45, 0, 0.15, 1);
export const SLIDE = bezier(0.4, 0, 0.12, 1);
/** The camera never stands entirely still. */
export const DRIFT: Curve = (x) => (1 - Math.cos(Math.PI * clamp(x))) / 2;
export const LINEAR: Curve = clamp;

export const mix = (a: number, b: number, share: number) => a + (b - a) * share;
export const round = (x: number) => Math.round(x * 1000) / 1000;

// Timeline ------------------------------------------------------------------

/** How a part looks at one moment. */
export interface Look {
	x: number;
	y: number;
	z: number;
	/** Shift down in percent of its own height. */
	yp: number;
	/** Scale, and scale in one direction. */
	s: number;
	sx: number;
	sy: number;
	/** Rotation in degrees. */
	rx: number;
	ry: number;
	rz: number;
	/** Opacity. */
	o: number;
	/** What is cut off: top, right, bottom, left and the radius of the corners. Starting with -40, nothing is. */
	c: number[];
	/** stroke-dashoffset */
	dash: number;
}
type Value = number | number[];
interface Move {
	from: number;
	until: number;
	target: Value;
	curve: Curve;
}
interface Part {
	start: Record<string, Value>;
	moves: Record<string, Move[]>;
	names: string[];
	isPlaced: boolean;
	last: Record<string, string>;
}
interface Steps {
	apply: (value: unknown) => void;
	steps: [number, unknown][];
	last: unknown;
}
type Styled = HTMLElement | SVGElement;

const DEFAULTS: Record<string, number> = { s: 1, sx: 1, sy: 1, o: 1 };
const PLACING = ["x", "y", "z", "yp", "s", "sx", "sy", "rx", "ry", "rz"];

/** How a stage leans back until it stands in the middle of the screen, and how much it follows the pointer. */
export interface Lean {
	max: number;
	over?: number;
	follows: number;
}
interface FilmOptions {
	/** How much of the stage has to be in view before it plays. */
	threshold?: number;
	/** Films with several laps are built anew for each of them. */
	laps?: number;
	/** The pause on the final picture, in milliseconds. */
	pause?: number;
	/** Films in the same queue play one after the other. */
	queue?: string;
	/** Seconds that a film may play while another one of its queue is on. */
	headStart?: number;
	/** How much of the stage has to be in view before it plays again. */
	replayAt?: number;
	/** For headlines: every second one comes from the other side. */
	index?: number;
}
export interface Role extends FilmOptions {
	name: string;
	/** A stage that is hidden at this width gets no film. */
	el: HTMLElement | null;
	build: (film: Film) => void;
	leans?: () => Lean;
}

export class Film {
	readonly el: HTMLElement;
	readonly name: string;
	readonly threshold: number;
	readonly laps: number;
	readonly pause: number;
	readonly queue?: string;
	readonly headStart: number;
	readonly replayAt: number;
	readonly index: number;
	private readonly build: (film: Film) => void;

	t = 0;
	lap = 0;
	/** Seconds. The film rests at `rest`, and starts again at `loopFrom` if it has one. */
	duration = 0;
	rest = 0;
	loopFrom: number | null = null;
	/** How close the camera is. */
	zoom = 1;

	state: "waiting" | "playing" | "resting" = "waiting";
	inView = false;
	ratio = 0;
	/** The pause is over, but nobody was looking. */
	isDue = false;
	timer: ReturnType<typeof setTimeout> | undefined;
	size: number[] = [];

	private parts = new Map<Styled, Part>();
	private stepList: Steps[] = [];
	private hooks: ((t: number) => void)[] = [];

	constructor(role: Role & { el: HTMLElement }) {
		this.name = role.name;
		this.el = role.el;
		this.build = role.build;
		this.threshold = role.threshold ?? 0.2;
		this.laps = role.laps ?? 1;
		this.pause = role.pause ?? 7000;
		this.queue = role.queue;
		this.headStart = role.headStart ?? 0;
		this.replayAt = role.replayAt ?? 0;
		this.index = role.index ?? 0;
		this.rebuild();
	}

	/** Measures and plans everything anew: at the start, for the next lap and after a change of size. */
	rebuild() {
		this.parts = new Map();
		this.stepList = [];
		this.hooks = [];
		this.duration = 0;
		this.rest = 0;
		this.loopFrom = null;
		this.build(this);
		this.rest ||= this.duration;
		for (const part of this.parts.values()) {
			for (const moves of Object.values(part.moves))
				moves.sort((a, b) => a.from - b.from);
			part.names = [
				...new Set([...Object.keys(part.start), ...Object.keys(part.moves)]),
			];
			part.isPlaced = part.names.some((name) => PLACING.includes(name));
		}
		this.draw(this.t, true);
	}

	/** How a part looks at the start. The first to say something counts. */
	set(el: Styled | null | undefined, look: Partial<Look>) {
		if (!el) return this;
		const part = this.partOf(el);
		for (const [name, value] of Object.entries(look))
			part.start[name] ??= value;
		return this;
	}

	/** From `from` until `until`, in seconds, to this look. */
	to(
		el: Styled | null | undefined,
		from: number,
		until: number,
		look: Partial<Look>,
		curve: Curve = LAND,
	) {
		if (!el) return this;
		const { moves } = this.partOf(el);
		for (const [name, target] of Object.entries(look)) {
			moves[name] ??= [];
			moves[name].push({ from, until, target, curve });
		}
		this.duration = Math.max(this.duration, until);
		return this;
	}

	/** Shown or hidden from this moment on, without a transition. */
	cut(el: Styled | null | undefined, at: number, opacity: 0 | 1) {
		return this.set(el, { o: opacity ? 0 : 1 }).to(
			el,
			at,
			at,
			{ o: opacity },
			LINEAR,
		);
	}

	/** A value that counts from each of these moments on, for texts and classes. */
	steps<T>(apply: (value: T) => void, ...steps: [number, T][]) {
		this.stepList.push({
			apply: apply as (value: unknown) => void,
			steps,
			last: undefined,
		});
		return this;
	}

	/** Runs with every picture. */
	eachFrame(hook: (t: number) => void) {
		this.hooks.push(hook);
		return this;
	}

	draw(t: number, everything = false) {
		this.t = Math.max(0, t);
		for (const [el, part] of this.parts)
			this.drawPart(el, part, this.t, everything);
		for (const item of this.stepList) {
			let value = item.steps[0][1];
			for (const [at, next] of item.steps) if (this.t >= at) value = next;
			if (everything || value !== item.last) {
				item.apply(value);
				item.last = value;
			}
		}
		for (const hook of this.hooks) hook(this.t);
	}

	/** Shows the final picture. */
	finish() {
		this.draw(this.rest, true);
		this.state = "resting";
		this.el.classList.remove("filming");
	}

	private partOf(el: Styled) {
		let part = this.parts.get(el);
		if (!part) {
			part = { start: {}, moves: {}, names: [], isPlaced: false, last: {} };
			this.parts.set(el, part);
		}
		return part;
	}

	private valueAt(part: Part, name: string, t: number): Value {
		let value = part.start[name] ?? DEFAULTS[name] ?? 0;
		for (const { from, until, target, curve } of part.moves[name] ?? []) {
			if (t < from) break;
			const share = until > from ? curve((t - from) / (until - from)) : 1;
			if (Array.isArray(target)) {
				const before = Array.isArray(value) ? value : [];
				value = target.map((x, i) => mix(before[i] ?? x, x, share));
			} else value = mix(value as number, target, share);
		}
		return value;
	}

	private drawPart(el: Styled, part: Part, t: number, everything: boolean) {
		const values: Record<string, Value> = {};
		for (const name of part.names) values[name] = this.valueAt(part, name, t);
		const get = (name: string) =>
			(values[name] ?? DEFAULTS[name] ?? 0) as number;
		const styles: Record<string, string> = {};
		if (part.isPlaced) {
			const [x, y, z] = [get("x"), get("y"), get("z")];
			let transform = "";
			if (x || y || z)
				transform += `translate3d(${round(x)}px,${round(y)}px,${round(z)}px)`;
			if (get("yp")) transform += ` translateY(${round(get("yp"))}%)`;
			if (get("rx")) transform += ` rotateX(${round(get("rx"))}deg)`;
			if (get("ry")) transform += ` rotateY(${round(get("ry"))}deg)`;
			if (get("rz")) transform += ` rotateZ(${round(get("rz"))}deg)`;
			const sx = get("s") * get("sx");
			const sy = get("s") * get("sy");
			if (sx !== 1 || sy !== 1)
				transform += ` scale(${roundFinely(sx)},${roundFinely(sy)})`;
			styles.transform = transform || "none";
		}
		if ("o" in values) {
			styles.opacity = String(round(get("o")));
			styles.visibility = get("o") <= 0.004 ? "hidden" : "visible";
		}
		if (values.c) {
			const c = values.c as number[];
			const inset = c.slice(0, 4).map((x) => `${round(x)}px`);
			styles.clipPath =
				c[0] === -40 && c.every((x) => x <= 0)
					? "none"
					: `inset(${inset.join(" ")} round ${round(c[4] ?? 0)}px)`;
		}
		if ("dash" in values) styles.strokeDashoffset = String(round(get("dash")));
		for (const [name, style] of Object.entries(styles)) {
			if (!everything && part.last[name] === style) continue;
			part.last[name] = style;
			el.style[name as "transform"] = style;
		}
	}
}
const roundFinely = (x: number) => Math.round(x * 1e5) / 1e5;

// Camera --------------------------------------------------------------------

export interface View {
	/** The point that comes to stand in the middle of what is in view. */
	px: number;
	py: number;
	/** How close. */
	m: number;
	rx: number;
	ry: number;
	rz: number;
}
const VIEW = ["px", "py", "m", "rx", "ry", "rz"] as const;

export const addCamera = (
	film: Film,
	world: HTMLElement,
	middle: { x: number; y: number },
) => {
	const styles = getComputedStyle(world);
	// Everything is drawn this much larger, and on an iPhone this much deeper instead. See home.css.
	const drawn = Number.parseFloat(styles.getPropertyValue("--g")) || 2;
	const depth = Number.parseFloat(styles.getPropertyValue("--depth")) || 1;
	const rest: View = { px: middle.x, py: middle.y, m: 1, rx: 0, ry: 0, rz: 0 };
	const plan: { from: number; until: number; view: View; curve: Curve }[] = [];

	film.eachFrame((t) => {
		// Zoom moves on a logarithmic scale, so it feels even.
		const now = { ...rest, m: 0 };
		for (const { from, until, view, curve } of plan) {
			if (t < from) break;
			const share = until > from ? curve((t - from) / (until - from)) : 1;
			for (const name of VIEW)
				now[name] = mix(
					now[name],
					name === "m" ? Math.log(view.m) : view[name],
					share,
				);
		}
		film.zoom = Math.exp(now.m);
		const scale = roundFinely(film.zoom / drawn);
		world.style.transform = [
			`translate3d(${middle.x}px,${middle.y}px,0)`,
			`rotateX(${round(now.rx)}deg)`,
			`rotateY(${round(now.ry)}deg)`,
			`rotateZ(${round(now.rz)}deg)`,
			depth === 1 ? `scale(${scale})` : `scale3d(${scale},${scale},${depth})`,
			`translate3d(${round(-now.px * drawn)}px,${round(-now.py * drawn)}px,0)`,
		].join(" ");
	});
	return {
		/** Moves to this view. Without one it goes back to the whole stage. */
		move(
			from: number,
			until: number,
			view: Partial<View>,
			curve: Curve = TRAVEL,
		) {
			plan.push({ from, until, view: { ...rest, ...view }, curve });
			film.duration = Math.max(film.duration, until);
		},
	};
};

// Measuring -----------------------------------------------------------------

export interface Box {
	x: number;
	y: number;
	w: number;
	h: number;
}

/**
 * Safari up to iOS 18 divides every measure by the zoom that an element lies under. With zoom inside zoom, the camera
 * would aim into the void.
 */
const dividesByZoom = (() => {
	const probe = document.createElement("div");
	probe.style.cssText = "position:absolute;width:10px;zoom:2";
	document.body.append(probe);
	const { width } = probe.getBoundingClientRect();
	probe.remove();
	return width < 15;
})();

/** Measures in the pixels that can be seen, in every browser. */
export const ruler = (): ((
	el: Element,
) => Pick<DOMRect, "left" | "top" | "width" | "height">) => {
	if (!dividesByZoom) return (el) => el.getBoundingClientRect();
	const zooms = new Map<Element, number>();
	const zoomOf = (el: Element | null): number => {
		if (!el || el === document.documentElement) return 1;
		let zoom = zooms.get(el);
		if (zoom === undefined) {
			const own = Number.parseFloat(getComputedStyle(el).zoom) || 1;
			zoom = zoomOf(el.parentElement) * own;
			zooms.set(el, zoom);
		}
		return zoom;
	};
	return (el) => {
		const box = el.getBoundingClientRect();
		const zoom = zoomOf(el);
		// Safari subtracts the scroll offset only after dividing.
		return {
			left: (box.left + scrollX) * zoom - scrollX,
			top: (box.top + scrollY) * zoom - scrollY,
			width: box.width * zoom,
			height: box.height * zoom,
		};
	};
};

/** Measures in the pixels of the app, relative to an element with this width. */
export const measureIn = (reference: Element, width: number) => {
	const measure = ruler();
	const origin = measure(reference);
	const scale = width / origin.width;
	return (el: Element): Box => {
		const box = measure(el);
		return {
			x: (box.left - origin.left) * scale,
			y: (box.top - origin.top) * scale,
			w: box.width * scale,
			h: box.height * scale,
		};
	};
};

/** Does something as if nothing on the stage had moved yet. */
export const withoutMotion = <T>(stage: HTMLElement, work: () => T): T => {
	for (const { style } of [stage, ...all("*", stage)]) {
		style.transform = "";
		style.clipPath = "";
		style.opacity = "";
		style.visibility = "";
	}
	const tilt = maybe(".tilt", stage);
	const { perspective } = stage.style;
	stage.style.perspective = "none";
	if (tilt) tilt.style.transform = "none";
	const result = work();
	stage.style.perspective = perspective;
	if (tilt) tilt.style.transform = "";
	return result;
};

// Parts ---------------------------------------------------------------------

/** The child with these classes. It is made the first time. */
export const childOf = (
	el: Element,
	tag: string,
	classes: string,
): HTMLElement => {
	const selector = `:scope > .${classes.split(" ").join(".")}`;
	const found = maybe(selector, el);
	if (found) return found;
	const child = document.createElement(tag);
	child.className = classes;
	child.setAttribute("aria-hidden", "true");
	el.append(child);
	return child;
};

const canvas = document.createElement("canvas").getContext("2d");
/** How wide a text is in the type of this element. */
export const textWidth = (text: string, el: Element) => {
	if (!canvas) return 0;
	const type = getComputedStyle(el);
	canvas.font = `${type.fontWeight} ${type.fontSize} ${type.fontFamily}`;
	const spacing = Number.parseFloat(type.letterSpacing) || 0;
	return canvas.measureText(text).width + text.length * spacing;
};

/** Draws a part even larger, where the camera comes especially close. */
export const sharpen = (el: HTMLElement | null, factor: number) => {
	if (!el || el.dataset.fine) return;
	if (getComputedStyle(el).getPropertyValue("--g").trim() === "1") return;
	const width = el.offsetWidth + 1;
	const height = el.offsetHeight;
	const shell = document.createElement("span");
	shell.dataset.shell = "";
	shell.style.cssText = `display:block;position:relative;flex:none;width:${width}px;height:${height}px`;
	el.before(shell);
	shell.append(el);
	el.dataset.fine = String(factor);
	el.style.cssText += `;position:absolute;left:0;top:0;width:${width}px;height:${height}px;zoom:${factor};scale:${1 / factor};transform-origin:0 0;transform-style:flat;transform:translateZ(0.01px)`;
};
