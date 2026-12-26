import { type FocusEvent, type ReactNode, useRef, useState } from "react";
import { useNearRows } from "../lib/near-rows";
import { Paper } from "./paper";

/** What a row says about its place, because a screen reader finds only the drawn ones. */
export interface RowPlace {
	"aria-posinset"?: number;
	"aria-setsize"?: number;
}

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
	/** Answers with a row that has a key and says `place`. */
	children: (entry: Entry, index: number, place: RowPlace) => ReactNode;
}) {
	const list = useRef<HTMLUListElement>(null);
	const near = useNearRows(list, entries.length);
	/** The row with the focus stays drawn as well, or somebody would lose their place. */
	const [focused, setFocused] = useState(-1);
	const keepFocused = ({ target }: FocusEvent) => {
		const row = target.closest("[aria-posinset]");
		setFocused(Number(row?.getAttribute("aria-posinset") ?? 0) - 1);
	};
	// One list, so that the open row is the same one near and far, and at its own place.
	const drawn: ReactNode[] = [];
	let next = 0;
	const draw = (index: number) => {
		const entry = entries[index];
		if (entry === undefined || index < next) return;
		if (index > next)
			drawn.push(<Gap key={`gap-${index}`} rows={index - next} />);
		drawn.push(
			children(entry, index, {
				"aria-posinset": index + 1,
				"aria-setsize": entries.length,
			}),
		);
		next = index + 1;
	};
	const kept = [openIndex, focused].sort((a, b) => a - b);
	for (const index of kept) if (index < near.from) draw(index);
	for (let index = near.from; index < near.to; index += 1) draw(index);
	for (const index of kept) if (index >= near.to) draw(index);
	return (
		<Paper ref={list} onFocus={keepFocused} {...props}>
			{drawn}
			{next < entries.length && <Gap rows={entries.length - next} />}
		</Paper>
	);
}

const Gap = ({ rows }: { rows: number }) => (
	<li aria-hidden style={{ height: `calc(${rows} * var(--spacing-row))` }} />
);
