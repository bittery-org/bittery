// On every page: colors, menu, copying, and one beat for the small scenes in the pictures.
// Without this script and with reduced motion, the finished picture stands everywhere.

/** The first element that matches, which has to be there. */
export const one = <T extends Element = HTMLElement>(
	selector: string,
	root: ParentNode = document,
): T => {
	const el = root.querySelector<T>(selector);
	if (!el) throw new Error(`Nothing on this page matches ${selector}`);
	return el;
};
export const maybe = <T extends Element = HTMLElement>(
	selector: string,
	root: ParentNode = document,
) => root.querySelector<T>(selector);
export const all = <T extends Element = HTMLElement>(
	selector: string,
	root: ParentNode = document,
) => [...root.querySelectorAll<T>(selector)];
const root = document.documentElement;
/** A text in the language of the page. */
export const t = (en: string, de: string) => (root.lang === "de" ? de : en);
export const reducedMotion = matchMedia("(prefers-reduced-motion: reduce)");
export const phoneQuery = matchMedia("(max-width: 704px)");

/** Private windows may refuse the storage. Then a choice counts until the page closes. */
const remember = (key: string, value?: string) => {
	try {
		if (value === undefined) return localStorage.getItem(key);
		localStorage.setItem(key, value);
	} catch {}
	return null;
};

// Colors ------------------------------------------------------------------

const themeButton = one("#theme");
const showTheme = (theme?: string) => {
	root.dataset.theme = theme;
	themeButton.setAttribute(
		"aria-label",
		theme === "dark"
			? t("Switch to light mode", "Helle Farben")
			: t("Switch to dark mode", "Dunkle Farben"),
	);
};
showTheme(root.dataset.theme);
themeButton.addEventListener("click", () => {
	const theme = root.dataset.theme === "dark" ? "light" : "dark";
	showTheme(theme);
	remember("theme", theme);
});
matchMedia("(prefers-color-scheme: light)").addEventListener("change", (e) => {
	if (!remember("theme")) showTheme(e.matches ? "light" : "dark");
});

// Menu --------------------------------------------------------------------

const menuButton = one("#menu-button");
const isMenuOpen = () => document.body.classList.contains("menu-open");
const setMenu = (open: boolean) => {
	document.body.classList.toggle("menu-open", open);
	menuButton.setAttribute("aria-expanded", String(open));
	menuButton.setAttribute(
		"aria-label",
		open ? t("Close menu", "Menü schließen") : t("Menu", "Menü"),
	);
};
menuButton.addEventListener("click", () => setMenu(!isMenuOpen()));
document.addEventListener("click", (e) => {
	const target = e.target as Element;
	if (!isMenuOpen() || target.closest("#menu-button")) return;
	if (target.closest("#menu a") || !target.closest("#menu")) setMenu(false);
});
window.addEventListener("keydown", (e) => {
	if (e.key !== "Escape" || !isMenuOpen()) return;
	setMenu(false);
	menuButton.focus();
});

// Copying -----------------------------------------------------------------
// data-copy names what the button copies. Without a name it is the code beside it.

const copyTimers = new WeakMap<Element, ReturnType<typeof setTimeout>>();
document.addEventListener("click", async (e) => {
	const button = (e.target as Element).closest<HTMLElement>("[data-copy]");
	if (!button) return;
	const source = button.dataset.copy
		? one(button.dataset.copy)
		: one("code", button.parentElement as HTMLElement);
	const label = one("span", button);
	try {
		await navigator.clipboard.writeText(source.textContent ?? "");
	} catch {
		// Without HTTPS there is no clipboard, but a selection can be copied.
		const range = document.createRange();
		const selection = getSelection();
		range.selectNodeContents(source);
		selection?.removeAllRanges();
		selection?.addRange(range);
		document.execCommand("copy");
		selection?.removeAllRanges();
	}
	button.classList.add("is-done");
	label.textContent = t("Copied", "Kopiert");
	clearTimeout(copyTimers.get(button));
	copyTimers.set(
		button,
		setTimeout(() => {
			button.classList.remove("is-done");
			label.textContent = t("Copy", "Kopieren");
		}, 2000),
	);
});

// Scenes ------------------------------------------------------------------
// A scene has an element, something that runs, and a picture at rest. Only one runs at a time, and only while it is
// in view. Out of view it stops and rests again.

type Wait = (ms: number) => Promise<void>;
interface Scene {
	el: Element;
	run: (wait: Wait) => Promise<void>;
	rest: () => void;
	/** Milliseconds until it may run again. */
	pause: number;
	freeAt: number;
	inView: boolean;
	aborted: boolean;
	retired: boolean;
	stop?: () => void;
}
const ABORT = Symbol("abort");
const scenes: Scene[] = [];
let running: Scene | null = null;
let paused = remember("motion") === "paused";
let alarm: ReturnType<typeof setTimeout> | undefined;

export const isPaused = () => paused;

export const addScene = (
	el: Element,
	run: Scene["run"],
	rest: Scene["rest"],
	pause: number,
) => {
	const scene: Scene = {
		el,
		run,
		rest,
		pause,
		freeAt: 0,
		inView: false,
		aborted: false,
		retired: false,
	};
	scenes.push(scene);
	sceneObserver.observe(el);
	return scene;
};

/** Whoever uses something themselves keeps their result: the scene does not play any more. */
export const retire = (scene: Scene) => {
	scene.retired = true;
	if (running === scene) abort(scene);
};

const wait = (ms: number, scene: Scene) =>
	new Promise<void>((resolve, reject) => {
		if (scene.aborted) {
			reject(ABORT);
			return;
		}
		const timer = setTimeout(resolve, ms);
		scene.stop = () => {
			clearTimeout(timer);
			reject(ABORT);
		};
	});
const abort = (scene: Scene) => {
	scene.aborted = true;
	scene.stop?.();
};
const playNext = () => {
	clearTimeout(alarm);
	if (running || paused || reducedMotion.matches || document.hidden) return;
	const next = scenes
		.filter((s) => s.inView && !s.retired)
		.sort((a, b) => a.freeAt - b.freeAt)[0];
	if (!next) return;
	const left = next.freeAt - Date.now();
	if (left > 0) {
		alarm = setTimeout(playNext, left);
		return;
	}
	running = next;
	next.aborted = false;
	next
		.run((ms) => wait(ms, next))
		.catch((error) => {
			if (error !== ABORT) throw error;
		})
		.finally(() => {
			next.rest();
			next.stop = undefined;
			running = null;
			const now = Date.now();
			for (const s of scenes)
				s.freeAt =
					s === next ? now + next.pause : Math.max(s.freeAt, now + 1600);
			playNext();
		});
};
const restart = () => {
	if (running) abort(running);
	playNext();
};
const sceneObserver = new IntersectionObserver(
	(entries) => {
		for (const entry of entries) {
			const scene = scenes.find((s) => s.el === entry.target);
			if (!scene) continue;
			const inView =
				entry.intersectionRatio >= 0.6 ||
				entry.intersectionRect.height > innerHeight * 0.55;
			if (inView && !scene.inView)
				scene.freeAt = Math.max(scene.freeAt, Date.now() + 1200);
			scene.inView = inView;
			if (!inView && running === scene) abort(scene);
		}
		playNext();
	},
	{ threshold: [0, 0.2, 0.4, 0.6, 0.8, 1] },
);
document.addEventListener("visibilitychange", () => {
	if (document.hidden && running) abort(running);
	playNext();
});
reducedMotion.addEventListener("change", restart);

const motionButton = one("#motion");
const labelMotion = () => {
	motionButton.textContent = paused
		? t("Play animations", "Animationen abspielen")
		: t("Pause animations", "Animationen anhalten");
};
labelMotion();
motionButton.addEventListener("click", () => {
	paused = !paused;
	remember("motion", paused ? "paused" : "playing");
	labelMotion();
	restart();
	dispatchEvent(new Event("motionchange"));
});
