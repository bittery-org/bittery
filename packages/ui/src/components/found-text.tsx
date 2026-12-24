import { foundPieces } from "../lib/find";

/** A name in which the letters somebody typed are bright and bold. */
export function FoundText({
	children,
	query,
}: {
	children: string;
	query: string;
}) {
	let at = 0;
	return foundPieces(children, query).map(({ text, isFound }) => {
		const key = at;
		at += text.length;
		return isFound ? (
			<mark key={key} className="bg-transparent font-semibold text-ink">
				{text}
			</mark>
		) : (
			<span key={key}>{text}</span>
		);
	});
}
