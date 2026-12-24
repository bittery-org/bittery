/**
 * Shared type definitions for decrypted vault items
 */

import type { ItemCategory } from "@bittery/api-contract";
import type {
	Address,
	CustomField,
	DecryptedItemData,
	ItemContextMetadata,
	PasswordHistoryEntry,
	PhoneNumber,
	PublicPasskey,
	TotpAlgorithm,
	TotpDigits,
} from "@bittery/types/item-data";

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

/**
 * Complete decrypted vault item with metadata and decrypted data
 * Extends DecryptedItemData with item metadata (id, timestamps, etc.)
 * Note: createdAt/updatedAt are strings (ISO format) as returned by tRPC
 */
export interface DecryptedItem extends DecryptedItemData {
	id: string;
	vaultId: string;
	category: ItemCategory;
	favorite: boolean;
	createdAt: string;
	updatedAt: string;
}

/** An Item used by read-only host views; private credential bytes are never required. */
export type PublicDecryptedItem = Omit<DecryptedItem, "passkeys"> & {
	passkeys?: PublicPasskey[];
};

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

export type DecryptedItemWithContext = DecryptedItem & ItemContextMetadata;
export type PublicDecryptedItemWithContext = PublicDecryptedItem &
	ItemContextMetadata;

/**
 * Category-specific display data types for read-only item views
 */

export interface LoginDisplayData {
	title: string;
	url?: string;
	urls?: string[];
	username?: string;
	password?: string;
	passwordHistory?: PasswordHistoryEntry[];
	passkeys?: PublicPasskey[];
	notes?: string;
	customFields?: CustomField[];
	tags?: string[];
	totpSecret?: string;
	totpIssuer?: string;
	totpAccountName?: string;
	totpAlgorithm?: TotpAlgorithm;
	totpDigits?: TotpDigits;
	totpPeriod?: number;
}

export interface SecureNoteDisplayData {
	title: string;
	note: string;
	tags?: string[];
}

export interface CreditCardDisplayData {
	title: string;
	cardholderName?: string;
	cardNumber?: string;
	cvv?: string;
	pin?: string;
	expiryDate?: string;
	billingAddress?: string;
	notes?: string;
	tags?: string[];
}

export interface IdentityDisplayData {
	title: string;
	firstName?: string;
	middleName?: string;
	lastName?: string;
	email?: string;
	addresses?: Address[];
	phoneNumbers?: PhoneNumber[];
	ssn?: string;
	passportNumber?: string;
	driversLicense?: string;
	identityCardNumber?: string;
	dateOfBirth?: string;
	notes?: string;
	tags?: string[];
}

export interface TotpDisplayData {
	title: string;
	totpSecret: string;
	totpIssuer?: string;
	totpAccountName?: string;
	totpAlgorithm?: TotpAlgorithm;
	totpDigits?: TotpDigits;
	totpPeriod?: number;
	notes?: string;
	tags?: string[];
}
