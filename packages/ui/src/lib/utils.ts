import { type ClassValue, clsx } from "clsx";
import { extendTailwindMerge } from "tailwind-merge";

/** It has to know the names from `tokens.css`, or it takes `text-row` for a colour and drops it. */
const twMerge = extendTailwindMerge({
	extend: {
		theme: {
			text: "mark tiny small row value lead big title secret hero".split(" "),
			"font-weight": ["quiet", "strong"],
			tracking: "hero title lead key caps".split(" "),
			radius: ["box", "in", "mark"],
			shadow: "raise float key main paper leaf search well tile ring".split(
				" ",
			),
			spacing: "row inset mid tile tap label".split(" "),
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
 * Display name for an account, matching the account switcher: team name, then
 * personal name, then the email local part — never the full address.
 */
export function getAccountLabel(account: {
	teamName?: string | null;
	name?: string | null;
	email: string;
}): string {
	return (
		account.teamName ||
		account.name ||
		account.email.split("@")[0] ||
		account.email
	);
}

/**
 * Whether picking an account is a real choice. One account is not a choice, so
 * every surface shows it instead of offering it.
 */
export function hasAccountChoice(accounts: { length: number }): boolean {
	return accounts.length > 1;
}

/**
 * The account a form should start on: the preferred one when it still exists,
 * otherwise the first. Keeps a stale or empty preference from leaving a
 * single-account form with nothing selected.
 */
export function resolveSelectedAccountId(
	accounts: readonly { accountId: string }[],
	preferredId: string | undefined,
): string | undefined {
	const preferred = accounts.find(
		(account) => account.accountId === preferredId,
	);
	return (preferred ?? accounts[0])?.accountId;
}

/**
 * The layer of whatever opens beside its button. It is set on the Portal and nowhere inside it: a modal
 * Menu or Select puts an unseen surface behind itself, and that has to lie above a dialog too. If not,
 * one click beside the menu would close both.
 */
export const portalLayer = "relative z-menu";
