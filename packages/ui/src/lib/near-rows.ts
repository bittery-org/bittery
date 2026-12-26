import { type RefObject, useLayoutEffect, useState } from "react";

/** Rows are drawn in steps, so that scrolling a little changes nothing. */
const STEP = 12;

interface Range {
	from: number;
	to: number;
}

const lists = new Set<() => void>();
let isScheduled = false;

/** One look at the page for all lists on it, at most once per frame. */
function lookAgain() {
	if (isScheduled) return;
	isScheduled = true;
	requestAnimationFrame(() => {
		isScheduled = false;
		for (const look of lists) look();
	});
}

/**
 * Which rows of a list lie within one window's height around the window. All rows have the height
 * `--spacing-row`, so the list has its full height from the start and nothing is measured one by one.
 */
export function useNearRows(
	list: RefObject<HTMLElement | null>,
	count: number,
): Range {
	// None before the first look, which comes before anything is painted. The list has its height by then.
	const [range, setRange] = useState<Range>({ from: 0, to: 0 });
	useLayoutEffect(() => {
		const look = () => {
			const element = list.current;
			if (!element) return;
			const top = element.getBoundingClientRect().top;
			const row = rowHeight();
			// The open row is higher, and what lies below it begins that much later.
			const open = element.querySelector<HTMLElement>(":scope > [data-open]");
			const above = top + Math.max(0, (open?.offsetHeight ?? 0) - row);
			const from = Math.floor((-innerHeight - above) / row / STEP) * STEP;
			const to = Math.ceil((2 * innerHeight - top) / row / STEP) * STEP;
			const next = {
				from: Math.max(0, Math.min(count, from)),
				to: Math.max(0, Math.min(count, to)),
			};
			setRange((now) =>
				now.from === next.from && now.to === next.to ? now : next,
			);
		};
		look();
		lists.add(look);
		if (lists.size === 1) {
			addEventListener("scroll", lookAgain, { passive: true });
			addEventListener("resize", lookAgain);
		}
		return () => {
			lists.delete(look);
			if (lists.size > 0) return;
			removeEventListener("scroll", lookAgain);
			removeEventListener("resize", lookAgain);
		};
	}, [list, count]);
	return range;
}

function rowHeight(): number {
	const root = getComputedStyle(document.documentElement);
	const rems = Number.parseFloat(root.getPropertyValue("--spacing-row"));
	// Whoever has larger text in their browser has larger rows too.
	return rems * Number.parseFloat(root.fontSize) || 44;
}
