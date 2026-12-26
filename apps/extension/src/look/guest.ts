/**
 * How a piece of Bittery lies on a website. No style sheet of Bittery comes there, so what is around the frame and the
 * sign in a field have their values here. Everything in the frame takes its own from `look.css`.
 */

import type { Brightness } from "../lib/ground";

/** As `--radius-box`. */
export const GUEST_RADIUS = "20px";

export const guestLook: Record<
	Brightness,
	{
		shadow: string;
		sign: { color: string; background: string; shadow: string };
	}
> = {
	light: {
		shadow:
			"0 0 0 1px oklch(0.2 0.03 285 / 0.13),0 2px 5px oklch(0.2 0.03 285 / 0.08),0 16px 40px -10px oklch(0.2 0.05 285 / 0.28)",
		sign: {
			color: "oklch(0.49 0.21 286)",
			background: "#fff",
			shadow:
				"0 0 0 1px oklch(0.2 0.03 285 / 0.14),0 1px 2px oklch(0 0 0 / 0.1)",
		},
	},
	dark: {
		shadow:
			"0 0 0 1px oklch(0.15 0.008 285),0 3px 8px oklch(0 0 0 / 0.16),0 20px 44px -12px oklch(0 0 0 / 0.42)",
		sign: {
			color: "oklch(0.775 0.125 290)",
			background: "oklch(0.268 0.0105 285)",
			shadow: "inset 0 0 0 1px oklch(1 0 0 / 0.1)",
		},
	},
};
