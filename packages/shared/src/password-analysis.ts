/**
 * How good a password is, for the Web and Desktop. The native apps ask `password_rating.rs` in Core:
 * whoever changes one of them changes the other one too.
 */

import zxcvbn from "zxcvbn";

/** A longer one takes too long to look at, and is not easier to guess. */
const RATED_LENGTH = 72;

/** What a person reads about a password they are choosing. A strong one is long as well. */
export function ratePassword(password: string): "weak" | "fair" | "strong" {
	const { score } = zxcvbn(password.slice(0, RATED_LENGTH));
	if (score < 3) return "weak";
	return score === 4 && password.length >= 14 ? "strong" : "fair";
}

/** Whether somebody could guess this password. A form calls the same ones weak. */
export const isWeakPassword = (password: string): boolean =>
	ratePassword(password) === "weak";
