import type { m as messages } from "@bittery/i18n/paraglide/messages";
import {
	type ImportMessageParams,
	ImportProviderError,
	type ImportSourceVaultNameCode,
	type ImportWarning,
} from "./formats";

type Messages = typeof messages;

function text(
	params: ImportMessageParams | undefined,
	key: string,
	fallback = "",
): string {
	const value = params?.[key];
	if (typeof value === "string") {
		return value;
	}
	if (typeof value === "number") {
		return String(value);
	}
	return fallback;
}

function number(
	params: ImportMessageParams | undefined,
	key: string,
	fallback = 0,
): number {
	const value = params?.[key];
	if (typeof value === "number" && Number.isFinite(value)) {
		return value;
	}
	if (typeof value === "string") {
		const parsed = Number(value);
		if (Number.isFinite(parsed)) {
			return parsed;
		}
	}
	return fallback;
}

/** What a format could not take over, or not as it was. */
export function warningText(warning: ImportWarning, m: Messages): string {
	switch (warning.code) {
		case "structured-note":
			return m.import_structured_note({ title: text(warning.params, "title") });
		case "dashlane-missing":
			return m.import_dashlane_missing({
				files: text(warning.params, "files"),
			});
		case "dashlane-extra":
			return m.import_dashlane_extra({
				count: number(warning.params, "count"),
			});
		case "dashlane-exclusions":
			return m.import_dashlane_exclusions();
		case "trash-skipped":
			return m.import_trash_skipped({ count: number(warning.params, "count") });
		case "history-skipped":
			return m.import_history_skipped({
				count: number(warning.params, "count"),
			});
		case "unresolved-reference":
			return m.import_unresolved_reference({
				title: text(warning.params, "title"),
			});
		case "invalid-item":
			return m.vaults_import_warning_invalid_item({
				itemNumber: number(warning.params, "itemNumber", 0),
				vaultName: text(warning.params, "vaultName"),
			});
		case "archived-skipped":
			return m.vaults_import_warning_archived_skipped({
				title: text(warning.params, "title"),
			});
		case "deleted-skipped":
			return m.vaults_import_warning_deleted_skipped({
				title: text(warning.params, "title"),
			});
		case "missing-title":
			return m.vaults_import_warning_missing_title({
				itemNumber: number(warning.params, "itemNumber", 0),
				vaultName: text(warning.params, "vaultName"),
				title: text(warning.params, "title"),
			});
		case "documents-skipped":
			return m.vaults_import_warning_documents_skipped({
				title: text(warning.params, "title"),
			});
		case "attachments-skipped": {
			const title = text(warning.params, "title");
			const files = text(warning.params, "files");
			return files
				? m.vaults_import_warning_files_skipped({ title, files })
				: m.vaults_import_warning_attachments_skipped({ title });
		}
		case "category-fallback": {
			const sourceCategory = text(warning.params, "sourceCategory");
			return m.vaults_import_warning_category_fallback({
				title: text(warning.params, "title"),
				sourceCategory:
					sourceCategory ||
					m.vaults_import_warning_fallback_unknown_source_category(),
			});
		}
		case "totp-secret-missing":
			return m.vaults_import_warning_totp_secret_missing({
				title: text(warning.params, "title"),
			});
		case "totp-kept-in-field":
			return m.vaults_import_warning_totp_kept_in_field({
				title: text(warning.params, "title"),
			});
		case "reprompt-not-supported":
			return m.vaults_import_warning_reprompt_not_supported({
				title: text(warning.params, "title"),
			});
		case "unsupported-item-type": {
			const sourceCategory = text(warning.params, "sourceCategory");
			return m.vaults_import_warning_unsupported_item_type({
				title: text(warning.params, "title"),
				sourceCategory:
					sourceCategory ||
					m.vaults_import_warning_fallback_unknown_source_category(),
			});
		}
		case "ssh-keys-skipped":
			return m.import_ssh_keys_skipped({
				title: text(warning.params, "title"),
			});
		case "passkeys-skipped":
			return m.vaults_import_warning_passkeys_skipped({
				title: text(warning.params, "title"),
			});
		case "linked-field-skipped":
			return m.vaults_import_warning_linked_field_skipped({
				title: text(warning.params, "title"),
				fieldName: text(warning.params, "fieldName"),
			});
		case "sync-account-skipped":
			return m.vaults_import_warning_sync_account_skipped();
		case "several-collections":
			return m.vaults_import_warning_several_collections({
				title: text(warning.params, "title"),
				vaultName: text(warning.params, "vaultName"),
				others: text(warning.params, "others"),
			});
		case "totp-settings-unsupported":
			return m.vaults_import_warning_totp_settings_unsupported({
				title: text(warning.params, "title"),
			});
		default:
			return m.vaults_import_warning_unknown();
	}
}

/** Why a file could not be read, and what to do instead. */
export function importErrorText(error: unknown, m: Messages): string {
	if (!(error instanceof ImportProviderError))
		return m.vaults_import_error_parse_failed();
	switch (error.code) {
		case "import-limit":
			return m.import_limit();
		case "import-damaged":
			return m.import_damaged();
		case "import-unlock":
			return m.import_unlock_failed();
		case "import-unsupported":
			return m.import_unsupported();
		case "unsupported-file-type":
			return m.vaults_import_error_unsupported_file_type({
				format: text(error.params, "format"),
			});
		case "archive-read-failed":
			return m.vaults_import_error_archive_read_failed();
		case "missing-export-data":
			return m.vaults_import_error_missing_export_data();
		case "read-export-data-failed":
			return m.vaults_import_error_read_export_data_failed();
		case "invalid-export-data-json":
			return m.vaults_import_error_invalid_export_data_json();
		case "no-vaults-found":
			return m.vaults_import_error_no_vaults_found();
		case "key-file-limit":
			return m.import_key_file_limit();
		case "unlock-limit":
			return m.import_unlock_limit();
		case "csv-empty-file":
			return m.vaults_import_error_csv_empty_file();
		case "csv-malformed-quoting":
			return m.vaults_import_error_csv_malformed_quoting();
		case "csv-duplicate-header":
			return m.vaults_import_error_csv_duplicate_header();
		case "csv-missing-header":
			return m.vaults_import_error_csv_missing_header({
				headers: text(error.params, "headers"),
			});
		case "csv-row-column-mismatch":
			return m.vaults_import_error_csv_row_column_mismatch({
				rowNumber: number(error.params, "rowNumber", 0),
				expectedColumns: number(error.params, "expectedColumns", 0),
				actualColumns: number(error.params, "actualColumns", 0),
			});
		case "csv-unknown-header-variant":
			return m.vaults_import_error_csv_unknown_header_variant({
				actualColumns: number(error.params, "actualColumns", 0),
				expected: text(error.params, "expected"),
			});
		case "bitwarden-encrypted-export-unsupported":
			return m.vaults_import_error_bitwarden_encrypted_export_unsupported();
		case "bitwarden-attachment-export-unsupported":
			return m.vaults_import_error_bitwarden_attachment_export_unsupported();
		case "keepassxc-keepass1-export-unsupported":
			return m.vaults_import_error_keepassxc_keepass1_export_unsupported();
		default:
			return m.vaults_import_error_parse_failed();
	}
}

/** Some formats have no name for a Vault. */
export function nameOfVault(
	{ name, nameCode }: { name: string; nameCode?: ImportSourceVaultNameCode },
	m: Messages,
): string {
	switch (nameCode) {
		case "no-folder":
			return m.vaults_import_source_vault_no_folder();
		case "no-collection":
			return m.vaults_import_source_vault_no_collection();
		case "chrome-passwords":
			return m.vaults_import_source_vault_chrome_passwords();
		case "no-group":
			return m.vaults_import_source_vault_no_group();
		default:
			return name;
	}
}
