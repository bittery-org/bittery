import type { RuntimeListItem } from "@bittery/client-runtime/presentation";
import {
	useRuntimeClient,
	useRuntimeMutation,
} from "@bittery/client-runtime/react";

/** A file of an Item, as Core shows it. */
type AttachmentItem = NonNullable<RuntimeListItem["attachments"]>[number];

type AttachmentOwner = Pick<
	RuntimeListItem,
	"id" | "accountId" | "attachments"
>;

function nameOf(attachment: AttachmentItem): string {
	if (!attachment.name)
		throw new Error("Runtime Attachment name is unavailable");
	return attachment.name;
}

/** Stores a file at an Item, also at one that is still on its way to the Server. */
export function useUploadFile() {
	const runtime = useRuntimeClient();
	return useRuntimeMutation({
		accountId: ({ accountId }: FileUpload) => accountId,
		mutationFn: (
			{ accountId, itemId, name, file, vaultId }: FileUpload,
			signal,
		) =>
			runtime.uploadAttachment(
				{
					accountId,
					itemId,
					name: name.trim() || file.name,
					contentType: file.type.trim() || "application/octet-stream",
					vaultId,
				},
				file,
				{ signal },
			),
	});
}

interface FileUpload {
	accountId: string;
	itemId: string;
	name: string;
	file: File;
	/** Where the Item has to be by then, if it was on its way to another Vault. */
	vaultId?: string;
}

type FileAddress = Pick<FileUpload, "vaultId"> & { attachmentId: string };

/** The files of an Item. Everything that runs ends when the Account is locked or left. */
export function useRuntimeItemAttachments(item: AttachmentOwner | null) {
	const runtime = useRuntimeClient();
	const owner = () => item?.accountId;
	const target = () => {
		if (!item?.accountId)
			throw new Error("Runtime Item authority is unavailable");
		return { accountId: item.accountId };
	};

	const download = useRuntimeMutation({
		accountId: owner,
		mutationFn: async (attachment: AttachmentItem, signal) => {
			const { accountId } = target();
			const fileName = nameOf(attachment);
			const file = await runtime.downloadAttachment(
				{ accountId, attachmentId: attachment.id },
				{ signal },
			);
			return { bytes: new Uint8Array(await file.arrayBuffer()), fileName };
		},
	});
	const rename = useRuntimeMutation({
		accountId: owner,
		mutationFn: (
			{ attachmentId, newName, vaultId }: FileAddress & { newName: string },
			signal,
		) => {
			const { accountId } = target();
			return runtime.renameAttachment(
				{ accountId, attachmentId, name: newName, vaultId },
				{ signal },
			);
		},
	});
	const remove = useRuntimeMutation({
		accountId: owner,
		mutationFn: ({ attachmentId, vaultId }: FileAddress, signal) => {
			const { accountId } = target();
			return runtime.deleteAttachment(
				{ accountId, attachmentId, vaultId },
				{ signal },
			);
		},
	});

	return {
		attachments: item?.attachments ?? [],
		upload: useUploadFile(),
		download,
		rename,
		remove,
	};
}
