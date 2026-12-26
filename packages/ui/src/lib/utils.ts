import { type ClassValue, clsx } from "clsx";
import { extendTailwindMerge } from "tailwind-merge";

/** It has to know the names from `tokens.css`, or it takes `text-row` for a colour and drops it. */
const twMerge = extendTailwindMerge({
	extend: {
		theme: {
			text: "mark tiny small row button value lead big title secret hero".split(
				" ",
			),
			"font-weight": ["quiet", "strong"],
			tracking: "hero title lead key caps".split(" "),
			radius: ["box", "in", "mark"],
			shadow:
				"raise float key main off paper leaf search search-on well tile ring".split(
					" ",
				),
			spacing:
				"row inset mid tile tap press sign wide choice choice-edge chooser value dot label".split(
					" ",
				),
			ease: ["move"],
			animate: "rise menu late pulse-late spinner".split(" "),
		},
		classGroups: {
			duration: [{ duration: ["fast", "slow"] }],
			"bg-image": ["bg-lift", "bg-leaf"],
		},
	},
});

export function cn(...inputs: ClassValue[]) {
	return twMerge(clsx(inputs));
}

export function getInitials(name: string): string {
	if (!name) return "??";
	const parts = name.trim().split(/\s+/);
	if (parts.length >= 2) {
		return `${parts[0]?.[0] ?? ""}${parts[1]?.[0] ?? ""}`.toUpperCase();
	}
	return name.slice(0, 2).toUpperCase();
}

/**
 * The layer of whatever opens beside its button. It is set on the Portal and nowhere inside it: a modal
 * Menu or Select puts an unseen surface behind itself, and that has to lie above a dialog too. If not,
 * one click beside the menu would close both.
 */
export const portalLayer = "relative z-menu";
