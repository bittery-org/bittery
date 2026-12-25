import type { DecryptedItemData, ItemCategory } from "@bittery/shared/types";

/**
 * Import providers currently supported by the shared import domain.
 * Keep as a strict union so future providers are added intentionally.
 */
export type ImportProviderId =
	| "1password-1pux"
	| "bittery-bttrx"
	| "bitwarden"
	| "chrome"
	| "firefox"
	| "keepassxc";

type ImportMessageValue = string | number;

export type ImportMessageParams = Record<string, ImportMessageValue>;

type ImportWarningCode =
	| "item-parse-failed"
	| "invalid-item"
	| "archived-skipped"
	| "deleted-skipped"
	| "missing-title"
	| "documents-skipped"
	| "attachments-skipped"
	| "category-fallback"
	| "totp-secret-missing"
	| "totp-kept-in-field"
	| "totp-settings-unsupported"
	| "reprompt-not-supported"
	| "unsupported-item-type"
	| "passkeys-skipped"
	| "linked-field-skipped"
	| "sync-account-skipped"
	| "several-collections";

export interface ImportWarning {
	code: ImportWarningCode;
	params?: ImportMessageParams;
}

export type ImportErrorCode =
	| "unsupported-file-type"
	| "archive-read-failed"
	| "missing-export-data"
	| "read-export-data-failed"
	| "invalid-export-data-json"
	| "no-vaults-found"
	| "no-items-found"
	| "csv-empty-file"
	| "csv-malformed-quoting"
	| "csv-duplicate-header"
	| "csv-missing-header"
	| "csv-row-column-mismatch"
	| "csv-unknown-header-variant"
	| "bitwarden-encrypted-export-unsupported"
	| "bitwarden-attachment-export-unsupported"
	| "keepassxc-keepass1-export-unsupported";

export class ImportProviderError extends Error {
	readonly code: ImportErrorCode;
	readonly params?: ImportMessageParams;

	constructor(code: ImportErrorCode, params?: ImportMessageParams) {
		super(code);
		this.name = "ImportProviderError";
		this.code = code;
		this.params = params;
	}
}

/**
 * Localizable names a provider can request for a synthetic source vault.
 * Providers live in `@bittery/shared` and have no i18n access, so they emit a
 * code and the app layer resolves it to a translated string.
 */
export type ImportSourceVaultNameCode =
	"no-folder" | "no-collection" | "chrome-passwords" | "no-group";

export interface ImportSourceVault {
	id: string;
	name: string;
	nameCode?: ImportSourceVaultNameCode;
}

export interface ImportSourceItem {
	sourceVaultId: string;
	category: ItemCategory;
	favorite: boolean;
	data: DecryptedItemData;
}

/** What stands in the file. Nothing of it is saved. */
export interface ImportPreview {
	sourceVaults: ImportSourceVault[];
	sourceItems: ImportSourceItem[];
	warnings: ImportWarning[];
	/** Other people had these Vaults too. No format says who. */
	isShared?: boolean;
}

export interface ImportProvider {
	id: ImportProviderId;
	title: string;
	/** The endings of its files: ".json,.csv". */
	fileAccept: string;
	parse(file: File): Promise<ImportPreview>;
}
