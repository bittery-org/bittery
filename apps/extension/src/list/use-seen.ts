import { type RefObject, useEffect, useRef } from "react";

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

/**
 * Whether a person has had the time to see this. The website around the frame can cover it, hide it or
 * put it under a button of its own, and only the browser knows about that.
 */
export function useSeen(
	target: RefObject<HTMLElement | null>,
): (event: Event) => boolean {
	const since = useRef<number | null>(null);
	const arrived = useRef({ pointer: 0, keys: 0 });
	useEffect(() => {
		if (!target.current) return;
		const observer = new IntersectionObserver(
			(entries) => {
				const last = entries.at(-1) as SeenEntry | undefined;
				if (!last?.isVisible) since.current = null;
				else since.current ??= performance.now();
			},
			{ threshold: 1, trackVisibility: true, delay: 100 } as object,
		);
		observer.observe(target.current);
		const stop = new AbortController();
		const { signal } = stop;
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
			observer.disconnect();
			stop.abort();
		};
	}, [target]);
	return (event) => {
		const now = performance.now();
		// A click with the keys has no pointer.
		const isPointer = event instanceof MouseEvent && event.detail > 0;
		const { pointer, keys } = arrived.current;
		return (
			since.current !== null &&
			now - since.current >= SEEN_FOR_MS &&
			now - (isPointer ? pointer : keys) >= THERE_FOR_MS
		);
	};
}
