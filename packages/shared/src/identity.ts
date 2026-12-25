/**
 * Identity utilities for formatting and masking personal information
 */

import type { Address } from "@bittery/types/item-data";

/** Owned by the leaf `@bittery/types` with the Item payload; re-exported unchanged. */
export type { Address, PhoneNumber } from "@bittery/types/item-data";

/**
 * Format address as single string
 */
export function formatAddress(address: Address): string {
	const parts = [
		address.street,
		address.city,
		address.state,
		address.zip,
		address.country,
	].filter(Boolean);

	return parts.join(", ");
}
