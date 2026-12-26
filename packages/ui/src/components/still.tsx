import { type ReactNode, useLayoutEffect, useRef } from "react";

/**
 * What somebody writes stays as it is while it is saved. Afterwards the focus is at what was wrong. If
 * nothing was, it is where it was, unless it has gone somewhere else.
 */
export function Still({
	isStill,
	children,
}: {
	isStill: boolean;
	children: ReactNode;
}) {
	const box = useRef<HTMLDivElement>(null);
	const focused = useRef<HTMLElement>(null);
	const wasStill = useRef(false);
	useLayoutEffect(() => {
		const { activeElement } = document;
		const isOver = wasStill.current && !isStill;
		wasStill.current = isStill;
		if (isStill) {
			if (box.current?.contains(activeElement))
				focused.current = activeElement as HTMLElement;
			return;
		}
		const wrong =
			isOver && box.current?.querySelector<HTMLElement>("[aria-invalid=true]");
		if (wrong) wrong.focus();
		else if (!activeElement || activeElement === document.body)
			focused.current?.focus({ preventScroll: true });
		focused.current = null;
	}, [isStill]);
	return (
		<div ref={box} inert={isStill} className="contents">
			{children}
		</div>
	);
}
