import type { ItemProjectionStatus } from "@bittery/client-runtime/protocol";
import {
	useRuntimeClient,
	useRuntimeMutation,
} from "@bittery/client-runtime/react";
import type { AttachmentItem } from "../items/form/item-attachments";

interface RuntimeAttachmentOwner {
	vaultId: string;
	id: string;
	accountId?: string;
	attachments?: AttachmentItem[];
	/** The Server takes no file for an Item it does not have yet. */
	runtimeStatus?: ItemProjectionStatus;
}

function nameOf(attachment: AttachmentItem): string {
	if (!attachment.name)
		throw new Error("Runtime Attachment name is unavailable");
	return attachment.name;
}

/** The files of an Item. Everything that runs ends when the Account is locked or left. */
export function useRuntimeItemAttachments(item: RuntimeAttachmentOwner | null) {
	const runtime = useRuntimeClient();
	const owner = () => item?.accountId;
	const target = () => {
		if (!item?.accountId)
			throw new Error("Runtime Item authority is unavailable");
		return { accountId: item.accountId, itemId: item.id };
	};

	const upload = useRuntimeMutation({
		accountId: owner,
		mutationFn: (file: File & { displayName?: string }, signal) =>
			runtime.uploadAttachment(
				{
					...target(),
					name: file.displayName?.trim() || file.name,
					contentType: file.type.trim() || "application/octet-stream",
				},
				file,
				{ signal },
			),
	});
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
			{ attachmentId, newName }: { attachmentId: string; newName: string },
			signal,
		) => {
			const { accountId } = target();
			return runtime.renameAttachment(
				{ accountId, attachmentId, name: newName },
				{ signal },
			);
		},
	});
	const remove = useRuntimeMutation({
		accountId: owner,
		mutationFn: (attachmentId: string, signal) => {
			const { accountId } = target();
			return runtime.deleteAttachment({ accountId, attachmentId }, { signal });
		},
	});

	return {
		attachments: item?.attachments ?? [],
		isLoading: false,
		attachmentUploadAvailable: item?.runtimeStatus !== "pending",
		decryptMeta: async (attachment: AttachmentItem) => ({
			name: nameOf(attachment),
		}),
		upload,
		download,
		rename,
		remove,
	};
}
