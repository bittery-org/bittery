import type { Address, PhoneNumber } from "@bittery/shared/identity";
import type {
	CustomField,
	DecryptedItemData,
	ItemCategory,
	PasswordHistoryEntry,
} from "@bittery/shared/types";
import { buildColumnIndex, parseCsv, readCsvColumn } from "../csv";
import {
	asRecord,
	buildCustomFieldId,
	filled,
	keptTotpField,
	normalizeExpiryDate,
	normalizeUrl,
	parseTotpValue,
	toArray,
	totpFields,
} from "../normalize";
import { parseJson, readText } from "../open-file";
import type {
	ImportPreview,
	ImportProvider,
	ImportSourceItem,
	ImportSourceVault,
	ImportWarning,
} from "../types";
import { ImportProviderError } from "../types";

/**
 * The columns that every CSV export of Bitwarden has. The one of a person has `folder` and `favorite`
 * too, the one of an organization has `collections`.
 */
const CSV_REQUIRED_HEADERS = [
	"type",
	"name",
	"notes",
	"fields",
	"reprompt",
	"login_uri",
	"login_username",
	"login_password",
	"login_totp",
];

const NO_FOLDER_VAULT_ID = "bitwarden-no-folder";

/** Fallback name; the app layer replaces it via `nameCode`. */
const NO_FOLDER_VAULT_NAME = "No Folder";

/** Where Items lie that are in no folder of a person, or in no collection of an organization. */
const NO_PLACE = {
	folder: {
		id: NO_FOLDER_VAULT_ID,
		name: NO_FOLDER_VAULT_NAME,
		nameCode: "no-folder",
	},
	collection: {
		id: "bitwarden-no-collection",
		name: "No Collection",
		nameCode: "no-collection",
	},
} as const;
type Place = keyof typeof NO_PLACE;

/** Bitwarden JSON item type discriminator. */
const JSON_ITEM_TYPE_LOGIN = 1;
const JSON_ITEM_TYPE_SECURE_NOTE = 2;
const JSON_ITEM_TYPE_CARD = 3;
const JSON_ITEM_TYPE_IDENTITY = 4;
const JSON_ITEM_TYPE_SSH_KEY = 5;

/** Bitwarden JSON custom-field type discriminator. Type 0 is plain text, the
 * default every non-boolean, non-linked field falls back to. */
const JSON_FIELD_TYPE_HIDDEN = 1;
const JSON_FIELD_TYPE_BOOLEAN = 2;
const JSON_FIELD_TYPE_LINKED = 3;

/** By their id in the file, or by their name if it has none, in the order in which they turn up. */
class SourceVaults extends Map<string, ImportSourceVault> {
	ensure(key: string, vault: ImportSourceVault): ImportSourceVault {
		const known = this.get(key) ?? vault;
		this.set(key, known);
		return known;
	}
}

export const bitwardenImportProvider: ImportProvider = {
	id: "bitwarden",
	title: "Bitwarden",
	fileAccept: ".json,.csv",

	async parse(file) {
		if (file.name.toLowerCase().endsWith(".zip")) {
			throw new ImportProviderError("bitwarden-attachment-export-unsupported");
		}
		const text = await readText(file, bitwardenImportProvider.fileAccept);

		// A ZIP renamed to `.json`/`.csv` is still an attachment export.
		if (text.startsWith("PK")) {
			throw new ImportProviderError("bitwarden-attachment-export-unsupported");
		}

		return file.name.toLowerCase().endsWith(".csv")
			? parseCsvExport(text)
			: parseJsonExport(text);
	},
};

// ---------------------------------------------------------------------------
// CSV export
// ---------------------------------------------------------------------------

function parseCsvExport(text: string): ImportPreview {
	// The whole file is parsed and structurally validated up front. Anything
	// structurally wrong throws here, before a single item is built.
	const place: Place = isOrganizationCsv(text) ? "collection" : "folder";
	const table = parseCsv(text, {
		requiredHeaders:
			place === "collection"
				? ["collections", ...CSV_REQUIRED_HEADERS]
				: ["folder", "favorite", ...CSV_REQUIRED_HEADERS],
	});
	const columns = buildColumnIndex(table.headers);

	if (table.rows.length === 0) {
		throw new ImportProviderError("no-items-found");
	}

	const warnings: ImportWarning[] = [];
	const vaults = new SourceVaults();
	const sourceItems: ImportSourceItem[] = [];

	table.rows.forEach((row, index) => {
		// Row 1 is the header, so the first data row is row 2.
		const rowNumber = index + 2;
		// Bitwarden writes several collections into one cell and reads them again like this.
		const [placeName = "", ...otherNames] =
			place === "collection"
				? readCsvColumn(row, columns, "collections")
						.split(",")
						.map((name) => name.trim())
						.filter(Boolean)
				: [readCsvColumn(row, columns, "folder").trim()];
		const { id: sourceVaultId, name: vaultName } = placeName
			? vaults.ensure(`${place}:${placeName}`, {
					id: `bitwarden-${place}-${index + 1}`,
					name: placeName,
				})
			: vaults.ensure("", NO_PLACE[place]);
		const itemId = `${sourceVaultId}-row-${rowNumber}`;

		const rawTitle = readCsvColumn(row, columns, "name").trim();
		const title = rawTitle || `Imported item ${index + 1}`;

		// Skipped rows are resolved before any per-item warning, so a row that
		// never reaches the vault does not also report a renamed title.
		// `archivedDate` is not in Bitwarden's published header but real exports
		// carry it. Absent in older exports, hence read rather than required.
		if (readCsvColumn(row, columns, "archivedDate").trim()) {
			warnings.push({ code: "archived-skipped", params: { title } });
			return;
		}

		if (!rawTitle) {
			warnings.push({
				code: "missing-title",
				params: { itemNumber: index + 1, vaultName, title },
			});
		}
		if (otherNames.length > 0)
			warnings.push(severalCollections(title, vaultName, otherNames));

		const sourceCategory = readCsvColumn(row, columns, "type").trim();
		const category = resolveCsvCategory(sourceCategory);
		if (!category) {
			warnings.push({
				code: "category-fallback",
				params: { title, sourceCategory },
			});
		}
		const resolvedCategory: ItemCategory = category ?? "login";

		if (readCsvColumn(row, columns, "reprompt").trim() === "1") {
			warnings.push({ code: "reprompt-not-supported", params: { title } });
		}

		const notes = readCsvColumn(row, columns, "notes");
		const customFields = parseCsvCustomFields(
			readCsvColumn(row, columns, "fields"),
			itemId,
		);

		const urls = readCsvColumn(row, columns, "login_uri")
			.split(",")
			.map((candidate) => normalizeUrl(candidate))
			.filter((candidate): candidate is string => Boolean(candidate));

		const username = filled(readCsvColumn(row, columns, "login_username"));
		const password = readCsvColumn(row, columns, "login_password");

		const rawTotp = readCsvColumn(row, columns, "login_totp").trim();
		const totp = rawTotp ? parseTotpValue(rawTotp) : null;
		if (rawTotp && !totp) {
			warnings.push({ code: "totp-kept-in-field", params: { title } });
			customFields.push(keptTotpField(itemId, customFields.length, rawTotp));
		}

		const data: DecryptedItemData =
			resolvedCategory === "secure-note"
				? {
						title,
						// `note` is required for secure notes; `notes` mirrors it so
						// the generic notes surface stays populated too.
						note: notes,
						...(notes ? { notes } : {}),
						...(customFields.length > 0 ? { customFields } : {}),
					}
				: {
						title,
						...(urls[0] ? { url: urls[0] } : {}),
						...(urls.length > 0 ? { urls } : {}),
						...(username ? { username } : {}),
						...(password ? { password } : {}),
						...(notes ? { notes } : {}),
						...(customFields.length > 0 ? { customFields } : {}),
						...totpFields(totp),
					};

		sourceItems.push({
			sourceVaultId,
			category: resolvedCategory,
			favorite: readCsvColumn(row, columns, "favorite").trim() === "1",
			data,
		});
	});

	return {
		sourceVaults: [...vaults.values()],
		sourceItems,
		warnings,
		isShared: place === "collection",
	};
}

/** The export of an organization begins with its `collections`. */
function isOrganizationCsv(text: string): boolean {
	return /^\uFEFF?\s*"?collections\b/i.test(text);
}

/** An Item has one Vault here. The person hears where else it was, because other people saw it there. */
const severalCollections = (
	title: string,
	vaultName: string,
	others: readonly string[],
): ImportWarning => ({
	code: "several-collections",
	params: { title, vaultName, others: others.join(", ") },
});

function resolveCsvCategory(sourceCategory: string): ItemCategory | null {
	switch (sourceCategory.toLowerCase()) {
		case "login":
			return "login";
		case "note":
			return "secure-note";
		default:
			return null;
	}
}

/**
 * The CSV `fields` column packs custom fields as `name: value`, one below the other. A value can have
 * several lines. Which fields were hidden it does not say, so all of them are.
 */
function parseCsvCustomFields(raw: string, itemId: string): CustomField[] {
	const fields: CustomField[] = [];
	for (const line of raw.split(/\r\n|\r|\n/)) {
		const [, label, value] = /^(.*?): (.*)$/.exec(line) ?? [];
		const last = fields.at(-1);
		if (label === undefined && last) last.value += `\n${line}`;
		else if (line.trim())
			fields.push({
				id: buildCustomFieldId(itemId, fields.length),
				label: (label ?? line).trim() || "Custom Field",
				value: value ?? "",
				type: "password",
			});
	}
	return fields;
}

// ---------------------------------------------------------------------------
// JSON export
// ---------------------------------------------------------------------------

function parseJsonExport(text: string): ImportPreview {
	const record = asRecord(parseJson(text));
	if (!record) {
		throw new ImportProviderError("invalid-export-data-json");
	}

	assertNotEncryptedJson(record);

	// The export of a person has `folders` in their place.
	const place: Place =
		toArray(record.collections).length > 0 ||
		(Array.isArray(record.collections) && !Array.isArray(record.folders))
			? "collection"
			: "folder";
	const items = toArray(record.items);
	if (items.length === 0) {
		throw new ImportProviderError("no-items-found");
	}

	const warnings: ImportWarning[] = [];
	const vaults = new SourceVaults();
	const sourceItems: ImportSourceItem[] = [];

	// They come first so that empty ones still surface in the preview.
	for (const entry of toArray(
		place === "collection" ? record.collections : record.folders,
	)) {
		const placeRecord = asRecord(entry);
		const id = readString(placeRecord?.id);
		const name = readString(placeRecord?.name);
		if (!id || !name) {
			continue;
		}
		vaults.ensure(`${place}:${id}`, { id: `bitwarden-${place}-${id}`, name });
	}

	items.forEach((rawItem, index) => {
		const item = asRecord(rawItem);
		if (!item) {
			warnings.push({
				code: "invalid-item",
				params: { itemNumber: index + 1, vaultName: NO_PLACE[place].name },
			});
			return;
		}

		// All of them are registered up front, so an unknown id is a dangling
		// reference. Falling back to the bucket for the rest keeps the raw GUID from
		// surfacing as a vault name the user is asked to map.
		const [
			{ id: sourceVaultId, name: vaultName } = vaults.ensure(
				"",
				NO_PLACE[place],
			),
			...otherVaults
		] = (
			place === "collection" ? toArray(item.collectionIds) : [item.folderId]
		).flatMap((id) => vaults.get(`${place}:${readString(id)}`) ?? []);
		const itemId = readString(item.id) ?? `bitwarden-item-${index + 1}`;

		const rawTitle = readString(item.name)?.trim();
		const title = rawTitle || `Imported item ${index + 1}`;

		// Skipped items are resolved before any per-item warning, so an item that
		// never reaches the vault does not also report a renamed title.
		// Trashed and archived are distinct states in Bitwarden and are reported
		// separately, but neither should land in a fresh vault as if it were live.
		if (readString(item.deletedDate)) {
			warnings.push({ code: "deleted-skipped", params: { title } });
			return;
		}

		if (readString(item.archivedDate)) {
			warnings.push({ code: "archived-skipped", params: { title } });
			return;
		}

		if (!rawTitle) {
			warnings.push({
				code: "missing-title",
				params: { itemNumber: index + 1, vaultName, title },
			});
		}

		const itemType = readNumber(item.type);
		const category = resolveJsonCategory(itemType);
		if (!category) {
			warnings.push({
				code: "unsupported-item-type",
				params: { title, sourceCategory: describeJsonItemType(itemType) },
			});
			return;
		}

		if (otherVaults.length > 0)
			warnings.push(
				severalCollections(
					title,
					vaultName,
					otherVaults.map(({ name }) => name),
				),
			);

		if (readNumber(item.reprompt) === 1) {
			warnings.push({ code: "reprompt-not-supported", params: { title } });
		}

		const notes = readString(item.notes) ?? "";
		const customFields = parseJsonCustomFields(
			toArray(item.fields),
			itemId,
			title,
			warnings,
		);

		let data: DecryptedItemData;
		switch (category) {
			case "login":
				data = buildJsonLoginData(
					item,
					title,
					notes,
					customFields,
					itemId,
					warnings,
				);
				break;
			case "secure-note":
				data = {
					title,
					note: notes,
					...(notes ? { notes } : {}),
					...(customFields.length > 0 ? { customFields } : {}),
				};
				break;
			case "credit-card":
				data = buildJsonCardData(item, title, notes, customFields);
				break;
			default:
				data = buildJsonIdentityData(item, title, notes, customFields, itemId);
				break;
		}

		sourceItems.push({
			sourceVaultId,
			category,
			favorite: item.favorite === true,
			data,
		});
	});

	return {
		sourceVaults: [...vaults.values()],
		sourceItems,
		warnings,
		isShared: place === "collection",
	};
}

/**
 * Reject password-protected and account-encrypted JSON exports explicitly.
 * Silently treating them as malformed plaintext would send the user hunting for
 * a corrupt file that is not corrupt.
 */
function assertNotEncryptedJson(record: Record<string, unknown>): void {
	if (
		record.encrypted === true ||
		record.passwordProtected === true ||
		"encKeyValidation_DO_NOT_EDIT" in record ||
		typeof record.data === "string"
	) {
		throw new ImportProviderError("bitwarden-encrypted-export-unsupported");
	}
}

function resolveJsonCategory(
	itemType: number | undefined,
): ItemCategory | null {
	switch (itemType) {
		case JSON_ITEM_TYPE_LOGIN:
			return "login";
		case JSON_ITEM_TYPE_SECURE_NOTE:
			return "secure-note";
		case JSON_ITEM_TYPE_CARD:
			return "credit-card";
		case JSON_ITEM_TYPE_IDENTITY:
			return "identity";
		default:
			// Type 5 is an SSH key; anything else is a format Bittery does not model.
			return null;
	}
}

function describeJsonItemType(itemType: number | undefined): string {
	switch (itemType) {
		case JSON_ITEM_TYPE_LOGIN:
			return "login";
		case JSON_ITEM_TYPE_SECURE_NOTE:
			return "note";
		case JSON_ITEM_TYPE_CARD:
			return "card";
		case JSON_ITEM_TYPE_IDENTITY:
			return "identity";
		case JSON_ITEM_TYPE_SSH_KEY:
			return "ssh-key";
		default:
			return `${itemType ?? "unknown"}`;
	}
}

function buildJsonLoginData(
	item: Record<string, unknown>,
	title: string,
	notes: string,
	customFields: CustomField[],
	itemId: string,
	warnings: ImportWarning[],
): DecryptedItemData {
	const login = asRecord(item.login);

	const urls = toArray(login?.uris)
		.map((entry) => readString(asRecord(entry)?.uri) ?? "")
		.map((candidate) => normalizeUrl(candidate))
		.filter((candidate): candidate is string => Boolean(candidate));

	const username = filled(login?.username);
	const password = readString(login?.password);

	const rawTotp = readString(login?.totp)?.trim();
	const totp = rawTotp ? parseTotpValue(rawTotp) : null;
	if (rawTotp && !totp) {
		warnings.push({ code: "totp-kept-in-field", params: { title } });
		customFields.push(keptTotpField(itemId, customFields.length, rawTotp));
	}

	if (toArray(login?.fido2Credentials).length > 0) {
		warnings.push({ code: "passkeys-skipped", params: { title } });
	}

	const passwordHistory = parsePasswordHistory(toArray(item.passwordHistory));

	return {
		title,
		...(urls[0] ? { url: urls[0] } : {}),
		...(urls.length > 0 ? { urls } : {}),
		...(username ? { username } : {}),
		...(password ? { password } : {}),
		...(notes ? { notes } : {}),
		...(customFields.length > 0 ? { customFields } : {}),
		...(passwordHistory.length > 0 ? { passwordHistory } : {}),
		...totpFields(totp),
	};
}

function buildJsonCardData(
	item: Record<string, unknown>,
	title: string,
	notes: string,
	customFields: CustomField[],
): DecryptedItemData {
	const card = asRecord(item.card);
	const cardholderName = filled(card?.cardholderName);
	const cardNumber = filled(card?.number);
	const cvv = filled(card?.code);
	const expiryDate = normalizeExpiryDate(
		readString(card?.expMonth) ?? readNumber(card?.expMonth),
		readString(card?.expYear) ?? readNumber(card?.expYear),
	);

	return {
		title,
		...(cardholderName ? { cardholderName } : {}),
		...(cardNumber ? { cardNumber } : {}),
		...(cvv ? { cvv } : {}),
		...(expiryDate ? { expiryDate } : {}),
		...(notes ? { notes } : {}),
		...(customFields.length > 0 ? { customFields } : {}),
	};
}

function buildJsonIdentityData(
	item: Record<string, unknown>,
	title: string,
	notes: string,
	customFields: CustomField[],
	itemId: string,
): DecryptedItemData {
	const identity = asRecord(item.identity);

	const street = [identity?.address1, identity?.address2, identity?.address3]
		.flatMap((line) => filled(line) ?? [])
		.join("\n");

	const city = filled(identity?.city) ?? "";
	const state = filled(identity?.state) ?? "";
	const zip = filled(identity?.postalCode) ?? "";
	const country = filled(identity?.country) ?? "";

	const addresses: Address[] =
		street || city || state || zip || country
			? [{ id: `${itemId}-address-1`, street, city, state, zip, country }]
			: [];

	const phone = filled(identity?.phone);
	const phoneNumbers: PhoneNumber[] = phone
		? [{ id: `${itemId}-phone-1`, label: "Other", number: phone }]
		: [];

	// Bittery has no dedicated slots for these, so they become custom fields
	// rather than being dropped.
	const extraFields: CustomField[] = [...customFields];
	for (const [label, value] of [
		["Title", filled(identity?.title)],
		["Company", filled(identity?.company)],
		["Username", filled(identity?.username)],
	] as const) {
		if (!value) {
			continue;
		}
		extraFields.push({
			id: buildCustomFieldId(itemId, extraFields.length),
			label,
			value,
			type: "text",
		});
	}

	const firstName = filled(identity?.firstName);
	const middleName = filled(identity?.middleName);
	const lastName = filled(identity?.lastName);
	const email = filled(identity?.email);
	const ssn = filled(identity?.ssn);
	const passportNumber = filled(identity?.passportNumber);
	const driversLicense = filled(identity?.licenseNumber);

	return {
		title,
		...(firstName ? { firstName } : {}),
		...(middleName ? { middleName } : {}),
		...(lastName ? { lastName } : {}),
		...(email ? { email } : {}),
		...(ssn ? { ssn } : {}),
		...(passportNumber ? { passportNumber } : {}),
		...(driversLicense ? { driversLicense } : {}),
		...(addresses.length > 0 ? { addresses } : {}),
		...(phoneNumbers.length > 0 ? { phoneNumbers } : {}),
		...(notes ? { notes } : {}),
		...(extraFields.length > 0 ? { customFields: extraFields } : {}),
	};
}

function parseJsonCustomFields(
	rawFields: unknown[],
	itemId: string,
	title: string,
	warnings: ImportWarning[],
): CustomField[] {
	const fields: CustomField[] = [];

	for (const rawField of rawFields) {
		const field = asRecord(rawField);
		if (!field) {
			continue;
		}

		const fieldType = readNumber(field.type);
		if (fieldType === JSON_FIELD_TYPE_LINKED) {
			// Linked fields reference another item's value; there is nothing to
			// carry across, so record the loss instead of importing an empty field.
			warnings.push({
				code: "linked-field-skipped",
				params: {
					title,
					fieldName: readString(field.name)?.trim() || "",
				},
			});
			continue;
		}

		fields.push({
			id: buildCustomFieldId(itemId, fields.length),
			label: readString(field.name)?.trim() || "Custom Field",
			value: readCustomFieldValue(field, fieldType),
			type: fieldType === JSON_FIELD_TYPE_HIDDEN ? "password" : "text",
		});
	}

	return fields;
}

function readCustomFieldValue(
	field: Record<string, unknown>,
	fieldType: number | undefined,
): string {
	const raw = field.value;
	if (fieldType === JSON_FIELD_TYPE_BOOLEAN) {
		if (typeof raw === "boolean") {
			return raw ? "true" : "false";
		}
		return readString(raw) === "true" ? "true" : "false";
	}
	return readString(raw) ?? "";
}

function parsePasswordHistory(rawHistory: unknown[]): PasswordHistoryEntry[] {
	const entries: PasswordHistoryEntry[] = [];
	for (const rawEntry of rawHistory) {
		const entry = asRecord(rawEntry);
		const password = readString(entry?.password);
		if (!password) {
			continue;
		}
		entries.push({
			password,
			changedAt: readString(entry?.lastUsedDate) ?? "",
		});
	}
	return entries;
}

function readString(value: unknown): string | undefined {
	return typeof value === "string" ? value : undefined;
}

function readNumber(value: unknown): number | undefined {
	if (typeof value === "number" && Number.isFinite(value)) {
		return value;
	}
	if (typeof value === "string") {
		const parsed = Number.parseInt(value, 10);
		return Number.isFinite(parsed) ? parsed : undefined;
	}
	return undefined;
}
