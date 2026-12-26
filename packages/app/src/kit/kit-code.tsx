import type { EmergencyKit } from "@bittery/client-runtime/client";
import { useRuntimeClient } from "@bittery/client-runtime/react";
import { cn } from "@bittery/ui";
import { useEffect, useState } from "react";

/** Dark and light, row by row. */
export type CodeCells = readonly (readonly boolean[])[];

/** `medium`: a fold or a spot on the paper does no harm. The quiet edge belongs to whoever draws it. */
export async function codeOf(text: string): Promise<CodeCells> {
	const { encodeQR } = await import("qr");
	const withEdge = encodeQR(text, "raw", { ecc: "medium", border: 1 });
	return withEdge.slice(1, -1).map((row) => row.slice(1, -1));
}

/** One path, with a line for each run of dark cells. A cell is one unit wide. */
export const pathOf = (cells: CodeCells): string =>
	cells
		.flatMap((row, y) => {
			const runs: string[] = [];
			for (let x = 0; x < row.length; x++) {
				if (!row[x]) continue;
				const from = x;
				while (row[x + 1]) x++;
				const length = x - from + 1;
				// The rows overlap a little, so that no printer leaves a white line between them.
				runs.push(`M${from} ${y}h${length}v1.03h-${length}z`);
			}
			return runs;
		})
		.join("");

/** For the picture of a sheet: it looks like a code and says nothing. */
const PICTURE: CodeCells = [
	"111110100111111",
	"100010011010001",
	"101011101010101",
	"100010110010001",
	"111110101011111",
	"000001100100000",
	"101100011011010",
	"010110100100110",
	"110010011101001",
	"000001101010100",
	"111110110100110",
	"100010001011001",
	"101011010110010",
	"100010111001101",
	"111110010110111",
].map((row) => [...row].map((cell) => cell === "1"));

/** The code on the sheet, or only a picture of one while there is nothing to say. */
export function KitCode({
	kit,
	className,
}: {
	kit?: EmergencyKit;
	className?: string;
}) {
	const cells = useKitCells(kit) ?? PICTURE;
	return (
		<svg
			aria-hidden
			viewBox={`0 0 ${cells.length} ${cells.length}`}
			shapeRendering="crispEdges"
			className={cn("fill-ink", className)}
			data-testid={cells === PICTURE ? undefined : "kit-code"}
		>
			<path d={pathOf(cells)} />
		</svg>
	);
}

function useKitCells(kit: EmergencyKit | undefined): CodeCells | null {
	const runtime = useRuntimeClient();
	const [cells, setCells] = useState<CodeCells | null>(null);
	useEffect(() => {
		if (!kit) return;
		let isShown = true;
		// Without the code the sheet is still complete: both keys stand on it.
		runtime
			.writeEmergencyKit(kit)
			.then(codeOf)
			.then(
				(next) => isShown && setCells(next),
				() => {},
			);
		return () => {
			isShown = false;
			setCells(null);
		};
	}, [runtime, kit]);
	return cells;
}
