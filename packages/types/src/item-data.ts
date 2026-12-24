/**
 * The decrypted Item payload vocabulary.
 *
 * It lives in this leaf package, not in `@bittery/shared`, so `@bittery/client-runtime`
 * can read it without depending on `shared`: `shared` depends on `crypto-port`, which
 * depends on `client-runtime`, and turbo rejects that cycle. `@bittery/shared/types` and
 * `@bittery/shared/identity` re-export every name here unchanged.
 */

/**
 * TOTP algorithm options (RFC 6238)
 */
export type TotpAlgorithm = "SHA1" | "SHA256" | "SHA512";

/**
 * TOTP digits options (typically 6 or 8)
 */
export type TotpDigits = 6 | 7 | 8;

/**
 * Custom field definition for vault items
 */
export interface CustomField {
	id: string;
	label: string;
	value: string;
	type: "text" | "password" | "email" | "url";
}

export interface PasswordHistoryEntry {
	password: string;
	changedAt: string;
}

export interface Address {
	id: string;
	street: string;
	city: string;
	state: string;
	zip: string;
	country: string;
}

export interface PhoneNumber {
	id: string;
	label: string;
	number: string;
}

/**
 * Stored passkey metadata for login items.
 * All fields are encrypted as part of the item data blob.
 */
export type PasskeyStatus = "active" | "suspect";
export type PasskeyStatusReason =
	"manual" | "unknown-credential" | "signing-error" | "other";

export interface Passkey {
	credentialId: string;
	rpId: string;
	rpName: string;
	userHandle: string;
	userName: string;
	userDisplayName: string;
	privateKey: string;
	publicKey: string;
	algorithm: number;
	signCount: number;
	transports: string[];
	createdAt: string;
	lastUsedAt?: string;
	status?: PasskeyStatus;
	statusReason?: PasskeyStatusReason;
	statusUpdatedAt?: string;
}

/** Credential metadata on ordinary Item reads. Signing material remains in private transfers. */
export type PublicPasskey = Omit<Passkey, "privateKey"> & {
	/** Core-issued stale-selection evidence when this metadata came from a Runtime projection. */
	publicKeyFingerprint?: string;
};

/**
 * Decrypted data payload for vault items (without metadata)
 * Contains all the actual sensitive data that gets encrypted/decrypted
 */
export interface DecryptedItemData {
	title: string;
	url?: string;
	urls?: string[];
	username?: string;
	password?: string;
	passwordHistory?: PasswordHistoryEntry[];
	passkeys?: Passkey[];
	notes?: string;
	note?: string;
	customFields?: CustomField[];
	// Tags - stored as part of encrypted data
	tags?: string[];
	// Credit card fields
	cardholderName?: string;
	cardNumber?: string;
	cvv?: string;
	pin?: string;
	expiryDate?: string;
	billingAddress?: string;
	// Identity fields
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
	// TOTP fields
	totpSecret?: string;
	totpIssuer?: string;
	totpAccountName?: string;
	totpAlgorithm?: TotpAlgorithm;
	totpDigits?: TotpDigits;
	totpPeriod?: number;
	linkedItemId?: string; // Optional link to a login item
}

/** Existing host presentation fields backed by a public Runtime Item projection. */
export type PublicDecryptedItemData = Omit<DecryptedItemData, "passkeys"> & {
	passkeys?: PublicPasskey[];
};

/** The account an item was read from, as the UI shows it. Only reachable via
 * {@link ItemContextMetadata}. */
interface ItemAccountContext {
	accountId?: string;
	email?: string;
	userId?: string;
	name?: string;
	serverUrl?: string;
	teamName?: string;
	teamAvatarUrl?: string | null;
}

export interface ItemContextMetadata {
	accountId?: string;
	accountEmail?: string;
	serverUrl?: string;
	account?: ItemAccountContext | null;
}
