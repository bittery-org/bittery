import type {
	ImportItemDraft,
	RuntimeClient,
} from "@bittery/client-runtime/client";
import { importLimits } from "@bittery/client-runtime/import-limits";
import type {
	ImportAttachment,
	ImportFormat,
	ImportVaultName,
	ImportWarning,
} from "@bittery/client-runtime/protocol";
import { getImportProvider, ImportProviderError } from "./formats";
import { type FoundShortForm, findShortForm } from "./short-forms";

/** A ZIP member stays in the source File. Only Core interprets the compressed bytes. */
export type ImportFile = File & { deflatedSize?: number };

/** A Vault, folder or group in the file of another app, with everything Bittery can take over. */
export interface FoundVault {
	id: string;
	/** Without one the format has no Vaults, or these Items lay in none. */
	name: string;
	nameCode?: ImportVaultName;
	items: ImportItemDraft[];
	/** By position in this Vault. Files never enter an Item draft or the progress notes. */
	files?: Map<number, ImportFile[]>;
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

/** The file port carries one byte stream. Core separates a selection by the supplied lengths. */
export async function readExport(
	file: File,
	format: ImportFormat,
	runtime: Pick<RuntimeClient, "openImport">,
	accountId: string,
	otherFiles: File[],
	unlock?: { password: string; keyFile?: File },
	signal?: AbortSignal,
): Promise<FoundExport & { hash: string }> {
	const files = [file, ...otherFiles];
	// The Desktop bridge materializes the entire Blob before Core can enforce MAX_INPUT.
	if ((unlock?.keyFile?.size ?? 0) > importLimits.keyFile)
		throw new ImportProviderError("key-file-limit");
	const limit = getImportProvider(format).archive
		? importLimits.archive
		: importLimits.input;
	if (files.reduce((total, f) => total + f.size, 0) > limit)
		throw new ImportProviderError("import-limit");
	const result = await runtime.openImport(
		{
			accountId,
			format,
			sources: files.map(({ name, size }) => ({ name, size })),
			password: unlock?.password ?? null,
			keyFile: unlock?.keyFile ? await encodedKey(unlock.keyFile) : null,
		},
		otherFiles.length ? new Blob(files) : file,
		{ signal },
	);
	if (result.type === "failed")
		throw new ImportProviderError(result.code, result.params);
	const vaults = result.vaults.map(
		({ id, name, nameCode, items, files: attachments }) => {
			const files = new Map<number, ImportFile[]>();
			for (const attachment of attachments) {
				const { item } = attachment;
				const group = files.get(item) ?? [];
				group.push(attachmentFile(file, attachment));
				files.set(item, group);
			}
			return {
				id,
				name,
				nameCode: nameCode ?? undefined,
				items,
				files: files.size ? files : undefined,
				shortForm: findShortForm(items),
			};
		},
	);
	return {
		hash: result.hash,
		vaults,
		itemCount: vaults.reduce((sum, v) => sum + v.items.length, 0),
		warnings: result.warnings,
		isShared: result.isShared,
	};
}

function attachmentFile(
	input: File,
	{ name, contentType: type, source }: ImportAttachment,
): ImportFile {
	if (source.type === "archive") {
		const bytes = input.slice(source.offset, source.offset + source.length);
		const file = new File([bytes], name, { type });
		return source.deflated
			? Object.assign(file, { deflatedSize: source.size })
			: file;
	}
	const binary = atob(source.base64);
	const bytes = new Uint8Array(binary.length);
	for (let i = 0; i < bytes.length; i++) bytes[i] = binary.charCodeAt(i);
	return new File([bytes], name, { type });
}

async function encodedKey(file: File) {
	const bytes = new Uint8Array(await file.arrayBuffer());
	try {
		let text = "";
		for (let i = 0; i < bytes.length; i += 8192)
			text += String.fromCharCode(...bytes.subarray(i, i + 8192));
		return btoa(text);
	} finally {
		bytes.fill(0);
	}
}
