import type { ImportItemDraft } from "@bittery/client-runtime/client";
import type { ItemDraft } from "@bittery/client-runtime/protocol";
import {
	getImportProvider,
	type ImportErrorCode,
	ImportProviderError,
	type ImportProviderId,
	type ImportSourceVault,
	type ImportWarning,
} from "./formats";
import { type FoundShortForm, findShortForm } from "./short-forms";

/** A Vault, folder or group in the file of another app, with everything Bittery can take over. */
export interface FoundVault {
	id: string;
	/** Without one the format has no Vaults, or these Items lay in none. */
	name: string;
	nameCode?: ImportSourceVault["nameCode"];
	items: ImportItemDraft[];
	/** What nearly all of its titles begin with. */
	shortForm: FoundShortForm | null;
}

export interface FoundExport {
	vaults: FoundVault[];
	itemCount: number;
	/** It is the one of a whole company, so other people had these Vaults too. */
	isShared: boolean;
	/** What does not come along, or not as it was. */
	warnings: ImportWarning[];
}

const EMPTY: readonly ImportErrorCode[] = [
	"csv-empty-file",
	"no-items-found",
	"no-vaults-found",
];

/** A file that has nothing in it is no broken one. */
function nothingIfEmpty(error: unknown) {
	if (!(error instanceof ImportProviderError) || !EMPTY.includes(error.code))
		throw error;
	return {
		sourceVaults: [],
		sourceItems: [],
		warnings: [],
		isShared: false,
	};
}

/** Reads the export of another app on this Device. Nothing is saved, and Vaults without Items are left out. */
export async function readExport(
	file: File,
	providerId: ImportProviderId,
): Promise<FoundExport> {
	const provider = getImportProvider(providerId);
	const {
		sourceVaults,
		sourceItems,
		warnings,
		isShared = false,
	} = await provider.parse(file).catch(nothingIfEmpty);
	const itemsOf = new Map<string, ImportItemDraft[]>();
	for (const item of sourceItems) {
		const { category, data, favorite } = provider.toDecryptedItemData(item);
		const items = itemsOf.get(item.sourceVaultId) ?? [];
		items.push({
			draft: {
				category: category === "totp" ? "authenticator" : category,
				data,
			} as ItemDraft,
			favorite,
		});
		itemsOf.set(item.sourceVaultId, items);
	}
	const vaults = sourceVaults.flatMap(({ id, name, nameCode }) => {
		const items = itemsOf.get(id);
		return items
			? [{ id, name, nameCode, items, shortForm: findShortForm(items) }]
			: [];
	});
	return {
		vaults,
		itemCount: vaults.reduce((sum, { items }) => sum + items.length, 0),
		isShared,
		warnings,
	};
}
