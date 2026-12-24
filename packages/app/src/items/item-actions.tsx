import type { DuplicateItemInput } from "@bittery/client-runtime/client";
import {
	canWriteVault,
	creatableVaults,
	errorText,
	isCancelled,
	type RuntimeVaultOption,
} from "@bittery/client-runtime/presentation";
import {
	useAccountPresentationState,
	useRuntimeClient,
	useRuntimeMutation,
} from "@bittery/client-runtime/react";
import { useI18n } from "@bittery/i18n/react";
import type { DecryptedItemData, ItemCategory } from "@bittery/shared/types";
import {
	Dialog,
	DialogContent,
	DialogHeader,
	DialogTitle,
	toast,
} from "@bittery/ui";
import { useNavigate, useParams } from "@tanstack/react-router";
import {
	createContext,
	type ReactNode,
	useContext,
	useMemo,
	useState,
} from "react";
import { usePlatform } from "../platform";
import { useAcceptItem } from "../runtime/use-accept-item";
import { useCreateShare } from "../runtime/use-create-share";
import { useRuntimeItemAttachments } from "../runtime/use-runtime-item-attachments";
import {
	useDeleteItem,
	useMoveItem,
	useRestoreItem,
	useToggleFavorite,
} from "../runtime/use-runtime-item-mutations";
import { useRuntimeShareHistory } from "../runtime/use-runtime-share-history";
import { useServerSendsMail } from "../runtime/use-server-sends-mail";
import { ShareHistoryDialog, ShareItemDialog } from "../sharing";
import { CreateItemSheet } from "./form/create-item-sheet";
import { EditItemSheet } from "./form/edit-item-sheet";
import { ItemAttachments } from "./form/item-attachments";
import { type Item, useItems } from "./items-provider";
import { MoveItemDialog } from "./move-item-dialog";
import { tagChoices } from "./tag-choices";
import { useItemEditor } from "./use-item-editor";

type DialogName = "share" | "shareHistory" | "files" | "move";

interface ItemActions {
	/** Opens the dialog for a new Item, in the Vault on the page if there is one. */
	create: (title?: string) => void;
	edit: (item: Item) => void;
	share: (item: Item) => void;
	showShareHistory: (item: Item) => void;
	manageFiles: (item: Item) => void;
	move: (item: Item) => void;
	duplicate: (item: Item) => void;
	toggleFavorite: (item: Item) => void;
	/** Into the Trash, with a way back. */
	trash: (item: Item) => void;
	/** Out of the Trash again. Says whether it worked. */
	restore: (item: Item) => Promise<boolean>;
	canWrite: (item: Item) => boolean;
}

const ActionsContext = createContext<ItemActions | null>(null);

export function useItemActions(): ItemActions {
	const actions = useContext(ActionsContext);
	if (!actions) throw new Error("A page needs ItemActionsProvider above it.");
	return actions;
}

/**
 * What somebody can do with an Item. The work and its dialogs live above the lists: a card is gone as
 * soon as its Item has moved, and the answer still has to reach somebody.
 */
export function ItemActionsProvider({ children }: { children: ReactNode }) {
	const { m } = useI18n();
	const runtime = useRuntimeClient();
	const navigate = useNavigate();
	const { accountId, items, vaults, tags, tagColor } = useItems();
	const { vaultId } = useParams({ strict: false }) as { vaultId?: string };
	const [newTitle, setNewTitle] = useState<string | null>(null);
	const [dialog, setDialog] = useAccountPresentationState<{
		name: DialogName;
		item: Item;
	}>(accountId);

	const acceptItem = useAcceptItem();
	const editor = useItemEditor(accountId);
	const deleteItem = useDeleteItem();
	const restoreItem = useRestoreItem();
	const moveItem = useMoveItem();
	const toggleFavorite = useToggleFavorite();
	const duplicateItem = useRuntimeMutation({
		accountId: () => accountId,
		mutationFn: (input: DuplicateItemInput, signal) =>
			runtime.duplicateItem(input, { signal }),
	});

	const attempt = async (work: () => Promise<unknown>) => {
		try {
			await work();
			return true;
		} catch (error) {
			if (!isCancelled(error)) toast.error(errorText(error));
			return false;
		}
	};
	const address = (item: Item) => ({
		itemId: item.id,
		vaultId: item.vaultId,
		accountId: item.accountId,
	});
	const openInVault = (targetVaultId: string, itemId: string) =>
		navigate({
			to: "/vaults/$vaultId",
			params: { vaultId: targetVaultId },
			search: { itemId },
		});
	/** Stays in the Vault on the page if the Item lies there, and shows it among all others if not. */
	const openNew = (targetVaultId: string, itemId: string) =>
		vaultId === targetVaultId
			? openInVault(targetVaultId, itemId)
			: navigate({ to: "/vaults", search: { itemId } });
	const open = (name: DialogName) => (item: Item) => setDialog({ name, item });

	const actions: ItemActions = {
		create: (title = "") => setNewTitle(title),
		edit: editor.open,
		share: open("share"),
		showShareHistory: open("shareHistory"),
		manageFiles: open("files"),
		move: open("move"),
		duplicate: (item) =>
			void attempt(async () => {
				const sourceGuard = item.projection.duplicateSourceGuard;
				if (!sourceGuard) throw new Error(m.error_gone());
				const { itemId } = await duplicateItem.mutateAsync({
					accountId: item.accountId,
					sourceItemId: item.id,
					sourceGuard,
					title: m.item_duplicate_title({ title: item.title }),
				});
				if (itemId) await openNew(item.vaultId, itemId);
			}),
		toggleFavorite: (item) =>
			void attempt(() =>
				toggleFavorite.mutateAsync({
					...address(item),
					favorite: !item.favorite,
				}),
			),
		trash: (item) =>
			void attempt(async () => {
				await deleteItem.mutateAsync(address(item));
				toast(m.item_trashed({ title: item.title }), {
					action: {
						label: m.undo(),
						onClick: () =>
							void attempt(() => restoreItem.mutateAsync(address(item))),
					},
				});
			}),
		restore: (item) =>
			attempt(async () => {
				await restoreItem.mutateAsync(address(item));
				toast(m.item_restored({ title: item.title, vault: item.vault.name }), {
					action: {
						label: m.undo(),
						onClick: () =>
							void attempt(() => deleteItem.mutateAsync(address(item))),
					},
				});
			}),
		canWrite: (item) => !item.unsaved && canWriteVault(vaults, item.vaultId),
	};

	const create = (
		data: DecryptedItemData,
		targetVaultId: string,
		category: ItemCategory,
	) =>
		acceptItem
			.accept({ accountId, vaultId: targetVaultId, category, data })
			.then(async ({ itemId }) => {
				setNewTitle(null);
				if (itemId) await openNew(targetVaultId, itemId);
				toast(m.item_saved({ title: data.title }));
			});

	const move = async (item: Item, target: RuntimeVaultOption) => {
		const send = (to: string) =>
			moveItem.mutateAsync({
				accountId: item.accountId,
				itemId: item.id,
				targetAccountId: item.accountId,
				targetVaultId: to,
			});
		if (!(await attempt(() => send(target.id)))) return;
		setDialog(null);
		// It has left this page, so the page goes along. A list of everything still has it.
		if (vaultId) await openInVault(target.id, item.id);
		toast(m.item_moved({ title: item.title, vault: target.name }), {
			action: {
				label: m.undo(),
				onClick: () => void attempt(() => send(item.vaultId)),
			},
		});
	};

	const writableVaults = creatableVaults(vaults);
	const choices = useMemo(() => tagChoices(tags, tagColor), [tags, tagColor]);
	const shown = dialog && {
		name: dialog.name,
		// What Core says now, or what it said last while the Item is on its way.
		item: items.find(({ id }) => id === dialog.item.id) ?? dialog.item,
	};
	const closeDialog = (isOpen: boolean) => {
		if (!isOpen) setDialog(null);
	};

	return (
		<ActionsContext.Provider value={actions}>
			{children}
			<CreateItemSheet
				open={newTitle !== null}
				onOpenChange={(isOpen) => {
					if (!isOpen) setNewTitle(null);
				}}
				initialTitle={newTitle ?? ""}
				tagChoices={choices}
				vaults={writableVaults}
				selectedVaultId={
					(writableVaults.find(({ id }) => id === vaultId) ?? writableVaults[0])
						?.id
				}
				onCreateItem={create}
			/>
			<EditItemSheet
				open={editor.item !== null}
				onOpenChange={(isOpen) => {
					if (!isOpen) editor.close();
				}}
				item={editor.item}
				isSubmitting={editor.isSubmitting}
				tagChoices={choices}
				dataTestId="edit-item-dialog"
				onUpdateItem={editor.submit}
			/>
			{shown?.name === "move" && (
				<MoveItemDialog
					item={shown.item}
					isMoving={moveItem.isPending}
					onMove={(target) => move(shown.item, target)}
					onClose={() => setDialog(null)}
				/>
			)}
			{shown?.name === "files" && (
				<FilesDialog item={shown.item} onClose={() => setDialog(null)} />
			)}
			{shown && (shown.name === "share" || shown.name === "shareHistory") && (
				<ShareDialogs {...shown} onOpenChange={closeDialog} />
			)}
		</ActionsContext.Provider>
	);
}

function ShareDialogs({
	name,
	item,
	onOpenChange,
}: {
	name: DialogName;
	item: Item;
	onOpenChange: (open: boolean) => void;
}) {
	const createShare = useCreateShare();
	const sendsMail = useServerSendsMail(usePlatform().publicApi);
	const isHistory = name === "shareHistory";
	const history = useRuntimeShareHistory(item.accountId, item.id, isHistory);
	return isHistory ? (
		<ShareHistoryDialog
			open
			onOpenChange={onOpenChange}
			links={history.links}
			isLoading={history.isLoading}
			failed={history.failed}
			onRetry={history.retry}
			onRevoke={history.revoke}
			onLoadAccessLogs={history.loadAccessLogs}
		/>
	) : (
		<ShareItemDialog
			open
			onOpenChange={onOpenChange}
			accountId={item.accountId}
			item={item}
			canLimitToEmails={sendsMail}
			onCreateShare={(request) => createShare.mutateAsync(request)}
		/>
	);
}

/** Files are stored at once and not together with a form, so they have a place of their own. */
function FilesDialog({ item, onClose }: { item: Item; onClose: () => void }) {
	const { m } = useI18n();
	const { openFile } = usePlatform();
	const { canWrite } = useItemActions();
	const files = useRuntimeItemAttachments(item);
	return (
		<Dialog open onOpenChange={(open) => !open && onClose()}>
			<DialogContent data-testid="item-files-dialog">
				<DialogHeader>
					<DialogTitle>{m.item_files_of({ title: item.title })}</DialogTitle>
				</DialogHeader>
				<ItemAttachments
					attachments={files.attachments}
					isLoading={files.isLoading}
					onDecryptMeta={files.decryptMeta}
					onUpload={(file) => files.upload.mutateAsync(file)}
					onPrepareUpload={files.prepareUpload}
					onDownload={(file) => files.download.mutateAsync(file)}
					onRename={(attachmentId, newName) =>
						files.rename.mutateAsync({ attachmentId, newName })
					}
					onDelete={(attachmentId) => files.remove.mutateAsync(attachmentId)}
					canEdit={canWrite(item)}
					canUpload={files.attachmentUploadAvailable}
					handleDownloadedFile={openFile}
				/>
			</DialogContent>
		</Dialog>
	);
}
