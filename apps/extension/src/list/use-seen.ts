import { type RefObject, useEffect, useRef } from "react";
import { onPixelRatio } from "@/lib/pixel-ratio";

/** Makes something out of what a person did themselves, once they could see what it is. */
export type Really = (
	act: () => void,
) => (event: { nativeEvent: Event }) => void;

const SEEN_FOR_MS = 500;

/** What TypeScript does not know yet. */
interface SeenEntry extends IntersectionObserverEntry {
	/** Nothing covers it, and nothing makes it see-through, moves or shrinks it. */
	readonly isVisible: boolean;
}

/** A list that jumps under the pointer, or under the keys, gets no click that was meant for the page. */
const THERE_FOR_MS = 150;

/** The browser rounds, also differently in the page and in here. */
const ROUNDING = 0.02;

/**
 * Whether a person has had the time to see this. The website around the frame can cover it, hide it or
 * put it under a button of its own, and only the browser knows about that. It says nothing about the size,
 * so that is compared with the one of the page. As long as nobody knows that one, no click counts.
 */
export function useSeen(
	target: RefObject<HTMLElement | null>,
	pageRatio: number | undefined,
): (event: Event) => boolean {
	const seenFor = useRef((): number => 0);
	const arrived = useRef({ pointer: 0, keys: 0 });
	useEffect(() => {
		if (!target.current || pageRatio === undefined) return;
		let isVisible = false;
		let since: number | undefined;
		let ratio = devicePixelRatio;
		/** With another size it begins anew, also when that is the right one again. */
		const look = () => {
			const now = performance.now();
			if (devicePixelRatio !== ratio) since = undefined;
			ratio = devicePixelRatio;
			if (!isVisible || !(Math.abs(ratio / pageRatio - 1) <= ROUNDING))
				since = undefined;
			else since ??= now;
			return now - (since ?? now);
		};
		seenFor.current = look;
		const observer = new IntersectionObserver(
			(entries) => {
				const last = entries.at(-1) as SeenEntry | undefined;
				isVisible = last?.isVisible === true;
				look();
			},
			{ threshold: 1, trackVisibility: true, delay: 100 } as object,
		);
		observer.observe(target.current);
		const stop = new AbortController();
		const { signal } = stop;
		onPixelRatio(look, signal);
		const options = { signal, capture: true };
		target.current.addEventListener(
			"pointerenter",
			({ target: at }) => {
				if (at === target.current) arrived.current.pointer = performance.now();
			},
			options,
		);
		window.addEventListener(
			"focus",
			({ target: at }) => {
				if (at === window) arrived.current.keys = performance.now();
			},
			options,
		);
		return () => {
			seenFor.current = () => 0;
			observer.disconnect();
			stop.abort();
		};
	}, [target, pageRatio]);
	return (event) => {
		const now = performance.now();
		// A click with the keys has no pointer.
		const isPointer = event instanceof MouseEvent && event.detail > 0;
		const { pointer, keys } = arrived.current;
		return (
			seenFor.current() >= SEEN_FOR_MS &&
			now - (isPointer ? pointer : keys) >= THERE_FOR_MS
		);
	};
}
