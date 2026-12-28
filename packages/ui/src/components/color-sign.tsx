import type { ReactNode } from "react";
import { usePicture } from "../lib/read-picture";
import { cn } from "../lib/utils";

export const SIGN_COLORS = [
	"teal",
	"blue",
	"green",
	"ochre",
	"orange",
	"red",
	"pink",
	"gray",
] as const;
export type SignColor = (typeof SIGN_COLORS)[number];

interface ColorSignProps {
	color: SignColor;
	sign: ReactNode;
	/** A picture of its own takes the place of the sign. */
	picture?: string | null;
	/** `line` is the coloured sign alone, for a line of text. `tile` lies on a ground of its colour. */
	look?: "line" | "tile";
	className?: string;
}

/** A sign in one of eight colours, as a Vault has one. */
export function ColorSign({
	color,
	sign,
	picture,
	look = "line",
	className,
}: ColorSignProps) {
	const read = usePicture(picture);
	return (
		<span
			aria-hidden
			style={{ color: `var(--color-vault-${color})` }}
			className={cn(
				"grid shrink-0 place-items-center overflow-hidden rounded-mark",
				look === "line"
					? "size-4 [&_svg]:size-full [&_svg]:stroke-2"
					: "size-10 bg-linear-to-b from-[color-mix(in_oklab,currentColor_26%,var(--color-page))] to-[color-mix(in_oklab,currentColor_18%,var(--color-page))] shadow-tile [&_svg]:size-1/2 [&_svg]:stroke-2",
				className,
			)}
		>
			{read ? (
				<img src={read.src} alt="" className="size-full object-cover" />
			) : (
				sign
			)}
		</span>
	);
}
