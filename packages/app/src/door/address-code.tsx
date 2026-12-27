import { useEffect, useState } from "react";
import { type CodeCells, codeOf, pathOf } from "../kit/kit-code";

/** On white in the dark too, because some cameras read no other code. */
export function AddressCode({ address }: { address: string }) {
	const [cells, setCells] = useState<CodeCells | null>(null);
	useEffect(() => {
		let isShown = true;
		void codeOf(address).then(
			(next) => isShown && setCells(next),
			() => {},
		);
		return () => {
			isShown = false;
		};
	}, [address]);
	return (
		<div className="light size-40 rounded-in bg-leaf p-3.5 shadow-key">
			{cells && (
				<svg
					aria-hidden
					viewBox={`0 0 ${cells.length} ${cells.length}`}
					shapeRendering="crispEdges"
					className="size-full fill-ink"
					data-testid="address-code"
				>
					<path d={pathOf(cells)} />
				</svg>
			)}
		</div>
	);
}
