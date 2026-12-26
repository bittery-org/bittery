import type { VaultExportPayload } from "../../../export/archive-format";
import { readArchive } from "../open-file";
import { type ImportProvider, ImportProviderError } from "../types";

export const bitteryBttrxImportProvider: ImportProvider = {
	id: "bittery-bttrx",
	title: "Bittery",
	fileAccept: ".bttrx",

	async parse(file) {
		const { vaults, items = [] } = (await readArchive(file, ".bttrx", (files) =>
			files.find(({ name }) => name === "export.json"),
		)) as Partial<VaultExportPayload>;
		if (!vaults?.length) throw new ImportProviderError("no-vaults-found");
		return {
			sourceVaults: vaults.map(({ id, name }) => ({ id, name })),
			sourceItems: items.map(({ vaultId, category, favorite, data }) => ({
				sourceVaultId: vaultId,
				category,
				favorite: favorite ?? false,
				data,
			})),
			// The files of an Item do not come along yet.
			warnings: items.flatMap(({ data, attachments = [] }) =>
				attachments.length > 0
					? {
							code: "attachments-skipped",
							params: {
								title: data?.title || "(no title)",
								files: attachments.map(({ filename }) => filename).join(", "),
							},
						}
					: [],
			),
		};
	},
};
