/** How a card is read: its brand, its number in groups and its date. Core checks what somebody writes. */

export type CardBrand =
	| "visa"
	| "mastercard"
	| "amex"
	| "discover"
	| "diners"
	| "jcb"
	| "unionpay"
	| "unknown";

const CARD_BRANDS: readonly [CardBrand, RegExp][] = [
	["visa", /^4/],
	["mastercard", /^(5[1-5]|2[2-7])/],
	["amex", /^3[47]/],
	["discover", /^(6011|65|64[4-9]|622)/],
	["diners", /^(36|38|30[0-5])/],
	["jcb", /^35/],
	["unionpay", /^62/],
];

/**
 * Detect card brand from card number
 */
export function detectCardBrand(cardNumber: string): CardBrand {
	const cleaned = cardNumber.replace(/\s/g, "");

	return (
		CARD_BRANDS.find(([, pattern]) => pattern.test(cleaned))?.[0] ?? "unknown"
	);
}

/**
 * Format card number with spaces for better readability
 */
export function formatCardNumber(
	cardNumber: string,
	brand?: CardBrand,
): string {
	const cleaned = cardNumber.replace(/\s/g, "");

	// American Express: 4-6-5 format
	if (brand === "amex") {
		return cleaned.replace(/(\d{4})(\d{6})(\d{5})/, "$1 $2 $3").trim();
	}

	// Diners: 4-6-4 format
	if (brand === "diners" && cleaned.length === 14) {
		return cleaned.replace(/(\d{4})(\d{6})(\d{4})/, "$1 $2 $3").trim();
	}

	// Default: groups of 4
	return cleaned.replace(/(\d{4})/g, "$1 ").trim();
}

/**
 * Parse expiry date (MM/YY or MM/YYYY format)
 */
export function parseExpiryDate(expiry: string): {
	month: number;
	year: number;
} | null {
	const cleaned = expiry.replace(/\s/g, "");
	const match = cleaned.match(/^(\d{1,2})\/?(\d{2,4})$/);

	if (!match) {
		return null;
	}

	const month = Number.parseInt(match[1] ?? "0", 10);
	let year = Number.parseInt(match[2] ?? "0", 10);

	// Convert 2-digit year to 4-digit
	if (year < 100) {
		year += 2000;
	}

	if (month < 1 || month > 12) {
		return null;
	}

	return { month, year };
}

/**
 * Format expiry date as MM/YY
 */
export function formatExpiryDate(expiry: string): string {
	const parsed = parseExpiryDate(expiry);
	if (!parsed) {
		return expiry;
	}

	const month = parsed.month.toString().padStart(2, "0");
	const year = parsed.year.toString().slice(-2);

	return `${month}/${year}`;
}
