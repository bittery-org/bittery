/**
 * Shared type definitions for decrypted vault items
 */

import type { ItemCategory } from "@bittery/api-contract";
import type { DecryptedItemData } from "@bittery/types/item-data";

/**
 * The decrypted Item payload family lives in the leaf `@bittery/types` so
 * `@bittery/client-runtime` can read it without a package cycle. Re-exported unchanged.
 */
export type {
	CustomField,
	DecryptedItemData,
	ItemContextMetadata,
	Passkey,
	PasskeyStatus,
	PasskeyStatusReason,
	PasswordHistoryEntry,
	PublicDecryptedItemData,
	PublicPasskey,
	TotpAlgorithm,
	TotpDigits,
} from "@bittery/types/item-data";
/**
 * Item categories for vault items. A closed set owned by the `item_category` PostgreSQL
 * enum and generated into the contract, re-exported here because this module is where
 * the decrypted-item vocabulary lives (ADR 0012).
 */
export type { ItemCategory };

// Deliberately withheld from shares: id, vaultId, favorite, createdAt, updatedAt,
// passwordHistory, passkeys, tags and linkedItemId are local-only or leak vault structure.
export interface SharedItemPayload
	extends Pick<
		DecryptedItemData,
		| "title"
		| "url"
		| "urls"
		| "username"
		| "password"
		| "notes"
		| "note"
		| "customFields"
		| "cardholderName"
		| "cardNumber"
		| "cvv"
		| "pin"
		| "expiryDate"
		| "billingAddress"
		| "firstName"
		| "middleName"
		| "lastName"
		| "email"
		| "addresses"
		| "phoneNumbers"
		| "ssn"
		| "passportNumber"
		| "driversLicense"
		| "identityCardNumber"
		| "dateOfBirth"
		| "totpSecret"
		| "totpIssuer"
		| "totpAccountName"
		| "totpAlgorithm"
		| "totpDigits"
		| "totpPeriod"
	> {
	category: ItemCategory;
}
