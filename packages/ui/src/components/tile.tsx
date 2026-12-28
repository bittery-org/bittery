import type { CSSProperties, ReactNode } from "react";
import { usePicture } from "../lib/read-picture";
import { cn } from "../lib/utils";

const HUES = [18, 48, 84, 150, 196, 236, 262, 330];

/** The same name has the same colour everywhere. */
function hueOf(name: string): number {
	let hash = 7;
	for (const letter of name) hash = (hash * 31 + letter.charCodeAt(0)) >>> 0;
	return HUES[hash % HUES.length] ?? 0;
}

const percent = (part: number) => `${(part * 100).toFixed(1)}%`;

interface TileProps {
	/** Gives the letter and its colour while there is no picture. */
	name: string;
	/** The picture of a service. It has to be readable, or the letter stays. */
	picture?: string | null;
	/** Instead of a picture or a letter. */
	sign?: ReactNode;
	className?: string;
}

/** The picture of an Item: the mark of the service, else a sign, else the first letter. */
export function Tile({ name, picture, sign, className }: TileProps) {
	const read = usePicture(picture);
	const look = read?.look;
	const kind = look
		? look.isPale
			? "pale"
			: look.kind
		: sign
			? "sign"
			: "letter";
	return (
		<span
			aria-hidden
			data-look={kind}
			className={cn(
				"tile relative grid size-tile shrink-0 place-items-center overflow-hidden rounded-mark font-semibold text-row leading-none tracking-normal after:absolute after:inset-0 after:rounded-[inherit] after:shadow-tile [&_.lucide]:size-[56%]",
				className,
			)}
			style={
				{
					"--hue": look ? look.hue : hueOf(name),
					"--tint": look?.tint,
					"--brightness": look?.brightness,
				} as CSSProperties
			}
		>
			{read && look ? (
				<img
					src={read.src}
					alt=""
					className="absolute aspect-square max-w-none"
					style={{
						width: percent(look.size),
						left: percent(look.left),
						top: percent(look.top),
					}}
				/>
			) : (
				(sign ?? name.trim().slice(0, 1).toUpperCase())
			)}
		</span>
	);
}
