import { type ReactNode, useLayoutEffect, useRef } from "react";

/**
 * What somebody writes stays as it is while it is saved. Afterwards the focus is where it was, unless it
 * has gone somewhere else.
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
	useLayoutEffect(() => {
		const { activeElement } = document;
		if (isStill) {
			if (box.current?.contains(activeElement))
				focused.current = activeElement as HTMLElement;
			return;
		}
		if (!activeElement || activeElement === document.body)
			focused.current?.focus({ preventScroll: true });
		focused.current = null;
	}, [isStill]);
	return (
		<div ref={box} inert={isStill} className="contents">
			{children}
		</div>
	);
}
