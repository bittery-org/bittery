import { type ReactNode, useRef } from "react";
import { useNearRows } from "../lib/near-rows";
import { Paper } from "./paper";

/** A `Paper` that may hold 1,500 rows, because it only draws what is near the window. */
export function LongPaper<Entry>({
	entries,
	openIndex,
	children,
	...props
}: Omit<Parameters<typeof Paper>[0], "children"> & {
	entries: readonly Entry[];
	/** The open row stays drawn wherever somebody scrolls. */
	openIndex: number;
	/** Answers with a row that has a key. */
	children: (entry: Entry, index: number) => ReactNode;
}) {
	const list = useRef<HTMLUListElement>(null);
	const near = useNearRows(list, entries.length);
	// One list, so that the open row is the same one near and far, and at its own place.
	const drawn: ReactNode[] = [];
	let next = 0;
	const draw = (index: number) => {
		const entry = entries[index];
		if (entry === undefined || index < next) return;
		if (index > next)
			drawn.push(<Gap key={`gap-${index}`} rows={index - next} />);
		drawn.push(children(entry, index));
		next = index + 1;
	};
	if (openIndex < near.from) draw(openIndex);
	for (let index = near.from; index < near.to; index += 1) draw(index);
	if (openIndex >= near.to) draw(openIndex);
	return (
		<Paper ref={list} {...props}>
			{drawn}
			{next < entries.length && <Gap rows={entries.length - next} />}
		</Paper>
	);
}

const Gap = ({ rows }: { rows: number }) => (
	<li aria-hidden style={{ height: `calc(${rows} * var(--spacing-row))` }} />
);
