import type { RuntimeClient } from "@bittery/client-runtime/client";
import { deriveAccountIdentity } from "@bittery/client-runtime/presentation";
import type { VaultExport } from "@bittery/client-runtime/protocol";
import type { DecryptedItemData } from "@bittery/shared/types";
import JSZip from "jszip";
import type { ExportedItem, VaultExportPayload } from "./archive-format";

export type ExportStage =
	| "idle"
	| "fetching"
	| "downloading-files"
	| "building-archive"
	| "completed"
	| "error";
export interface ExportProgress {
	stage: ExportStage;
	totalItems: number;
	processedItems: number;
	totalAttachments: number;
	processedAttachments: number;
}

export const NO_EXPORT: ExportProgress = {
	stage: "idle",
	totalItems: 0,
	processedItems: 0,
	totalAttachments: 0,
	processedAttachments: 0,
};

/** Everything in these Vaults of the open Account, or in all of them, as one file that nobody encrypted. */
export async function createVaultArchive(
	runtime: RuntimeClient,
	report: (progress: ExportProgress) => void,
	signal: AbortSignal,
	onlyVaultIds?: readonly string[],
): Promise<Blob> {
	signal.throwIfAborted();
	const session = runtime.session().getSnapshot();
	const identity = deriveAccountIdentity(session);
	if (session.state !== "unlocked" || !session.accountId || !identity)
		throw new Error("Unlock an Account before exporting");
	const accountId = session.accountId;
	const shown = runtime.items(accountId).getSnapshot();
	if (shown.state !== "ready" || shown.value.accountId !== accountId)
		throw new Error("Runtime Items are not ready for export");
	const vaultIds = onlyVaultIds
		? [...onlyVaultIds]
		: shown.value.vaults.map((vault) => vault.vaultId);

	const { vaults, items } = await runtime.exportVaults(
		{ accountId, vaultIds },
		{ signal },
	);
	const progress: ExportProgress = {
		stage: "downloading-files",
		totalItems: items.length,
		processedItems: items.length,
		totalAttachments: items.flatMap((item) => item.attachments ?? []).length,
		processedAttachments: 0,
	};
	report({ ...progress });

	const zip = new JSZip();
	const exported: ExportedItem[] = [];
	for (const item of items) {
		const attachments: ExportedItem["attachments"] = [];
		for (const attachment of item.attachments ?? []) {
			const { attachmentId, name, contentType } = attachment;
			const file = await runtime.downloadAttachment(
				{ accountId, attachmentId },
				{ signal },
			);
			const bytes = new Uint8Array(await file.arrayBuffer());
			zip.file(`files/${item.itemId}/${name}`, bytes);
			attachments.push({ filename: name, contentType, data: base64(bytes) });
			progress.processedAttachments += 1;
			report({ ...progress });
		}
		exported.push(exportedItem(item, attachments));
	}

	signal.throwIfAborted();
	report({ ...progress, stage: "building-archive" });
	const usedVaults = new Set(items.map((item) => item.vaultId));
	const exportedVaults = vaults
		.filter((vault) => usedVaults.has(vault.vaultId))
		.map(({ vaultId, name, vaultType, icon }) => ({
			id: vaultId,
			name,
			type: vaultType,
			icon: icon ?? null,
		}));
	const payload: VaultExportPayload = {
		version: "1",
		exportDate: new Date().toISOString(),
		exportedBy: { email: identity.email },
		vaults: exportedVaults,
		items: exported,
		metadata: {
			totalItems: exported.length,
			totalVaults: exportedVaults.length,
		},
	};
	zip.file("export.json", JSON.stringify(payload, null, 2));
	const archive = await zip.generateAsync({ type: "blob" }, () =>
		signal.throwIfAborted(),
	);
	signal.throwIfAborted();
	report({ ...progress, stage: "completed" });
	return archive;
}

function exportedItem(
	item: VaultExport["items"][number],
	attachments: ExportedItem["attachments"],
): ExportedItem {
	const { category, data } = item.data;
	return {
		id: item.itemId,
		vaultId: item.vaultId,
		category: category === "authenticator" ? "totp" : category,
		favorite: item.favorite,
		data: data as DecryptedItemData,
		attachments,
		createdAt: item.createdAt,
		updatedAt: item.updatedAt,
	};
}

function base64(bytes: Uint8Array): string {
	let binary = "";
	for (let offset = 0; offset < bytes.length; offset += 8192)
		binary += String.fromCharCode(...bytes.subarray(offset, offset + 8192));
	return btoa(binary);
}
