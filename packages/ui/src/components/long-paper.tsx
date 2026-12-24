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
	children: (entry: Entry, index: number) => ReactNode;
}) {
	const list = useRef<HTMLUListElement>(null);
	const near = useNearRows(list, entries.length);
	const isFar = (index: number) => index < near.from || index >= near.to;
	const open = entries[openIndex];
	const farOpen = open !== undefined && isFar(openIndex);
	return (
		<Paper ref={list} {...props}>
			<Gap rows={near.from - (farOpen && openIndex < near.from ? 1 : 0)} />
			{farOpen && openIndex < near.from && children(open, openIndex)}
			{entries
				.slice(near.from, near.to)
				.map((entry, index) => children(entry, near.from + index))}
			{farOpen && openIndex >= near.to && children(open, openIndex)}
			<Gap
				rows={
					entries.length - near.to - (farOpen && openIndex >= near.to ? 1 : 0)
				}
			/>
		</Paper>
	);
}

const Gap = ({ rows }: { rows: number }) =>
	rows > 0 && (
		<li aria-hidden style={{ height: `calc(${rows} * var(--spacing-row))` }} />
	);
