import type { DecryptedItemData } from "@bittery/shared/types";
import { buildColumnIndex, parseCsv, readCsvColumn } from "../csv";
import {
	filled,
	keptTotpField,
	normalizeUrl,
	parseTotpValue,
	totpFields,
} from "../normalize";
import { readText } from "../open-file";
import type {
	ImportPreview,
	ImportProvider,
	ImportSourceItem,
	ImportSourceVault,
	ImportWarning,
} from "../types";
import { ImportProviderError } from "../types";

/**
 * Column layouts KeePassXC's own exporter writes, each pinned to a fixture in
 * `__tests__/fixtures/keepassxc`.
 *
 * `CsvExporter::exportHeader` (`src/format/CsvExporter.cpp`) hard-codes the
 * order, so matching is exact and ordered: a header that is merely similar is a
 * file shape we have never seen and must not guess at. Both the GUI's
 * *Database → Export → Export to CSV…* and `keepassxc-cli export --format csv`
 * go through this one exporter.
 *
 * Widen this list only together with a new pinned fixture.
 */
const HEADER_VARIANTS: readonly (readonly string[])[] = [
	// KeePassXC >= 2.6.3, which added TOTP, Icon and the two timestamps.
	[
		"group",
		"title",
		"username",
		"password",
		"url",
		"notes",
		"totp",
		"icon",
		"last modified",
		"created",
	],
	// KeePassXC 2.0 - 2.6.2.
	["group", "title", "username", "password", "url", "notes"],
];

/**
 * KeePass 1.x's documented CSV header. It overlaps with nothing above, so it
 * would be rejected anyway — it is detected by name only so the user is told
 * they exported from the wrong product instead of reading a column diff.
 */
const KEEPASS1_HEADERS = [
	"account",
	"login name",
	"password",
	"web site",
	"comments",
];

/** For entries that lie in no group. The app layer replaces its name via `nameCode`. */
const NO_GROUP: ImportSourceVault = {
	id: "keepassxc-no-group",
	name: "No Group",
	nameCode: "no-group",
};

export const keepassxcImportProvider: ImportProvider = {
	id: "keepassxc",
	title: "KeePassXC",
	fileAccept: ".csv",

	parse: async (file) => parseCsvExport(await readText(file, ".csv")),
};

function parseCsvExport(text: string): ImportPreview {
	// The whole file is tokenized and structurally validated up front, then the
	// header layout is matched against a pinned variant. Both happen before a
	// single item is built, so an unrecognized export can never produce a
	// partial preview.
	const table = parseCsv(text, { requiredHeaders: [] });
	assertKnownHeaderVariant(table.headers);

	if (table.rows.length === 0) {
		throw new ImportProviderError("no-items-found");
	}

	const columns = buildColumnIndex(table.headers);
	const warnings: ImportWarning[] = [];
	// By the path of the group. Somebody can have called one "No Group" too, so that one has no path here.
	const vaults = new Map<string, ImportSourceVault>();
	const sourceItems: ImportSourceItem[] = [];

	table.rows.forEach((row, index) => {
		const groupName = readGroupName(readCsvColumn(row, columns, "group"));
		const vault =
			vaults.get(groupName) ??
			(groupName
				? { id: `keepassxc-group-${groupName}`, name: groupName }
				: NO_GROUP);
		vaults.set(groupName, vault);
		const { id: sourceVaultId, name: vaultName } = vault;
		// Row 1 is the header, so the first data row is row 2.
		const itemId = `keepassxc-row-${index + 2}`;

		const rawTitle = readCsvColumn(row, columns, "title").trim();
		const username = filled(readCsvColumn(row, columns, "username"));
		const password = readCsvColumn(row, columns, "password");
		const rawUrl = readCsvColumn(row, columns, "url").trim();
		const notes = readCsvColumn(row, columns, "notes");
		// Absent in the six-column layout, where this reads as empty.
		const rawTotp = readCsvColumn(row, columns, "totp").trim();

		// Resolved before any per-item warning, so a row that never reaches a
		// vault does not also report a derived title. KeePassXC lets an entry be
		// completely blank, and such a row carries nothing to import and nothing
		// to name an item after.
		if (!rawTitle && !username && !password && !rawUrl && !notes && !rawTotp) {
			warnings.push({
				code: "invalid-item",
				params: { itemNumber: index + 1, vaultName },
			});
			return;
		}

		const title = rawTitle || `Imported item ${index + 1}`;
		if (!rawTitle) {
			warnings.push({
				code: "missing-title",
				params: { itemNumber: index + 1, vaultName, title },
			});
		}

		const url = normalizeUrl(rawUrl);

		const totp = rawTotp ? parseTotpValue(rawTotp) : null;
		if (rawTotp && !totp) {
			warnings.push({ code: "totp-kept-in-field", params: { title } });
		}
		if (totp && hasUnsupportedTotpSettings(rawTotp)) {
			warnings.push({ code: "totp-settings-unsupported", params: { title } });
		}

		const data: DecryptedItemData = {
			title,
			...(url ? { url, urls: [url] } : {}),
			...(username ? { username } : {}),
			...(password ? { password } : {}),
			...(notes ? { notes } : {}),
			...(rawTotp && !totp
				? { customFields: [keptTotpField(itemId, 0, rawTotp)] }
				: {}),
			...totpFields(totp),
		};

		sourceItems.push({
			sourceVaultId,
			category: "login",
			// KeePassXC has no concept of a favourite entry.
			favorite: false,
			data,
		});
	});

	return { sourceVaults: [...vaults.values()], sourceItems, warnings };
}

function assertKnownHeaderVariant(headers: string[]): void {
	const actual = headers.map((header) => header.trim().toLowerCase());

	const matches = HEADER_VARIANTS.some(
		(variant) =>
			variant.length === actual.length &&
			variant.every((header, index) => header === actual[index]),
	);
	if (matches) {
		return;
	}

	if (
		KEEPASS1_HEADERS.length === actual.length &&
		KEEPASS1_HEADERS.every((header, index) => header === actual[index])
	) {
		throw new ImportProviderError("keepassxc-keepass1-export-unsupported");
	}

	throw new ImportProviderError("csv-unknown-header-variant", {
		headers: headers.join(","),
		expected: HEADER_VARIANTS.map((variant) => variant.join(",")).join(" | "),
	});
}

/**
 * Turn a KeePassXC group path into the source vault name the user maps.
 *
 * `CsvExporter::exportGroup` starts every path at the database's root group, so
 * the first segment is the same for every row and names the database rather than
 * a folder the user filed anything under — it is dropped. The rest of the path is
 * kept verbatim, `/` separators included, so `Root/Work/Servers` arrives as one
 * `Work/Servers` vault rather than being flattened into `Work` or exploded into a
 * hierarchy Bittery has no way to represent.
 *
 * An empty result means the entry sat directly in the root group; the caller
 * routes those into the synthetic "No Group" vault.
 */
function readGroupName(rawGroup: string): string {
	const segments = rawGroup.split("/");
	return segments.slice(1).join("/").trim();
}

/**
 * KeePassXC always exports TOTP as an `otpauth://` URI — `Entry::totpSettingsString`
 * passes `forceOtp`, so even entries stored in the legacy `[step];[digits]` or
 * KeeOtp attribute formats are converted on the way out — but it can describe
 * settings Bittery cannot reproduce. Bittery would then generate a valid-looking
 * code that does not match the one KeePassXC shows, so the loss is reported.
 *
 * Two cases exist today:
 *
 * - a non-empty `encoder` (Steam's alphabet is the only one KeePassXC ships), and
 * - a `digits` count outside 6-8, which `TotpDigits` cannot hold.
 */
function hasUnsupportedTotpSettings(rawTotp: string): boolean {
	let params: URLSearchParams;
	try {
		params = new URL(rawTotp).searchParams;
	} catch {
		// A bare base32 seed carries no settings to lose.
		return false;
	}

	if ((params.get("encoder") ?? "").trim()) {
		return true;
	}

	const digits = params.get("digits");
	if (digits !== null) {
		const parsed = Number.parseInt(digits, 10);
		if (parsed !== 6 && parsed !== 7 && parsed !== 8) {
			return true;
		}
	}

	return false;
}
