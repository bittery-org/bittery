import { useLayoutEffect, useState } from "react";
import { onPixelRatio } from "@/lib/pixel-ratio";
import { MOVED } from "@/runtime/list-messages";

export interface Seen {
	/** From now on there is something else to see. */
	renew(): void;
	/** Whether the key counts that somebody has just pressed in the field of the page. */
	countsKey(): boolean;
}

const SEEN_FOR_MS = 500;

/** What TypeScript does not know yet. */
interface SeenEntry extends IntersectionObserverEntry {
	/** Nothing covers it, and nothing makes it see-through, moves or shrinks it. */
	readonly isVisible: boolean;
}

/** What comes under the pointer, or under the keys, gets no press that was meant for the page. */
const THERE_FOR_MS = 150;

/** The browser rounds, also differently in the page and in here. */
const ROUNDING = 0.02;

const refuse = (event: Event) => {
	event.preventDefault();
	event.stopImmediatePropagation();
};

function createSeen() {
	/** How long it has been in sight, in its own size. */
	let seenFor = () => 0;
	let lookAgain = () => {};
	let newSince = performance.now();
	const arrived = { pointer: 0, keys: 0 };
	let by: keyof typeof arrived = "keys";
	/** The press that goes on now began too early. */
	let isRefused = false;

	const renew = () => {
		newSince = performance.now();
	};
	/** A website can move a window that it has opened, and nobody says so. */
	let place = `${screenX} ${screenY}`;
	const lookAtWindow = () => {
		const before = place;
		place = `${screenX} ${screenY}`;
		if (place !== before) renew();
	};
	/** A press that comes too early begins the time anew. So whoever presses on and on chooses nothing. */
	const counts = () => {
		lookAtWindow();
		const now = performance.now();
		const isSeen =
			seenFor() >= SEEN_FOR_MS &&
			now - newSince >= SEEN_FOR_MS &&
			now - arrived[by] >= THERE_FOR_MS;
		if (!isSeen) {
			renew();
			lookAgain();
		}
		return isSeen;
	};
	const countsKey = () => {
		by = "keys";
		isRefused = false;
		return counts();
	};

	/** Nothing in here hears of a press that does not count. */
	const guard = (signal: AbortSignal) => {
		const listen = <Type extends keyof WindowEventMap>(
			type: Type,
			hear: (event: WindowEventMap[Type]) => void,
		) =>
			document.addEventListener(type, hear as EventListener, {
				signal,
				capture: true,
			});
		listen("pointerdown", (event) => {
			by = "pointer";
			isRefused = !counts();
			if (isRefused) refuse(event);
		});
		// What it began with may be gone before it ends.
		for (const type of ["mousedown", "pointerup", "mouseup", "click"] as const)
			listen(type, (event) => {
				if (isRefused || !counts()) refuse(event);
				if (type === "click") isRefused = false;
			});
		listen("keydown", (event) => {
			const { key, repeat, target } = event;
			const isWriting = key === " " && target instanceof HTMLInputElement;
			if ((key !== "Enter" && key !== " ") || isWriting) return;
			// Whoever holds it down began before this was there.
			if (repeat || !countsKey()) refuse(event);
		});
		listen("pointerenter", ({ target }) => {
			if (target !== document.documentElement) return;
			arrived.pointer = performance.now();
			lookAtWindow();
		});
		window.addEventListener(
			"focus",
			({ target }) => {
				if (target === window) arrived.keys = performance.now();
			},
			{ signal },
		);
		window.addEventListener(
			"message",
			({ data, source }) => {
				if (data !== MOVED || source !== window.parent) return;
				renew();
				// The list may now stand above what covered it.
				lookAgain();
			},
			{ signal },
		);
	};

	const watch = (pageRatio: number, signal: AbortSignal) => {
		// All that is in here, also what lies over the rest of it.
		const target = document.documentElement;
		let isVisible = false;
		let since: number | undefined;
		const look = () => {
			const now = performance.now();
			const hasOwnSize = Math.abs(devicePixelRatio / pageRatio - 1) <= ROUNDING;
			since = isVisible && hasOwnSize ? (since ?? now) : undefined;
			return now - (since ?? now);
		};
		seenFor = look;
		const observer = new IntersectionObserver(
			(entries) => {
				const last = entries.at(-1) as SeenEntry | undefined;
				isVisible = last?.isVisible === true;
				look();
			},
			{ threshold: 1, trackVisibility: true, delay: 100 } as object,
		);
		observer.observe(target);
		// After some changes of the page the browser calls it covered until something in it is drawn again.
		lookAgain = () => {
			if (isVisible) return;
			observer.unobserve(target);
			observer.observe(target);
		};
		onPixelRatio(look, signal);
		signal.addEventListener("abort", () => {
			seenFor = () => 0;
			lookAgain = () => {};
			observer.disconnect();
		});
	};
	return { renew, countsKey, guard, watch };
}

/**
 * A press counts once a person has had half a second to see what stands here, uncovered, in its own size and
 * at its own place. The website around the frame can cover it, hide it or put it under a button of its own.
 * Only the browser knows about the first two. It says nothing about the size, so that is compared with the
 * one of the page, and as long as nobody knows that one, nothing counts. Where it stands the content script
 * says.
 */
export function useSeen(pageRatio: number | undefined): Seen {
	const [seen] = useState(createSeen);
	// With the drawing, so that nothing stands there unguarded.
	useLayoutEffect(() => {
		const stop = new AbortController();
		seen.guard(stop.signal);
		return () => stop.abort();
	}, [seen]);
	useLayoutEffect(() => {
		if (pageRatio === undefined) return;
		const stop = new AbortController();
		seen.watch(pageRatio, stop.signal);
		return () => stop.abort();
	}, [seen, pageRatio]);
	return seen;
}
