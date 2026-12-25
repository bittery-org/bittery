import {
	type DuplicateItemInput,
	type FormDraft,
	RuntimeRequestError,
} from "@bittery/client-runtime/client";
import {
	canWriteVault,
	creatableVaults,
	errorText,
	isCancelled,
	type RuntimeVaultOption,
	unsavedReason,
} from "@bittery/client-runtime/presentation";
import {
	useAccountPresentationState,
	useRuntimeClient,
	useRuntimeMutation,
} from "@bittery/client-runtime/react";
import { useI18n } from "@bittery/i18n/react";
import { toast as sayAnywhere } from "@bittery/ui";
import { useNavigate, useParams } from "@tanstack/react-router";
import {
	createContext,
	type ReactNode,
	useContext,
	useEffect,
	useEffectEvent,
	useState,
} from "react";
import { useBackStep, useLeave, useLoss } from "../frame/leaving";
import { messagesAbout, useToast } from "../frame/messages";
import { useAcceptItem } from "../runtime/use-accept-item";
import {
	useDeleteItem,
	useMoveItem,
	useRestoreItem,
	useToggleFavorite,
	useUpdateItem,
} from "../runtime/use-runtime-item-mutations";
import { CreatedLinkProvider } from "../sharing/created-link";
import { useVaultKeyTalk } from "../vaults/vault-key-talk";
import { readKept, useDropDraft } from "./entry/kept-draft";
import type { FileProgress, ItemChange } from "./entry/use-entry-form";
import type { Writing } from "./entry/writing";
import { type Item, ItemsWithOpened, useItems } from "./items-provider";
import { NewItemDialog } from "./new-item-dialog";
import { useOpenItem } from "./open-item";
import { useIsLeftBehind, useItemEditor } from "./use-item-editor";

/** What the open card shows instead of the Item. */
export type CardView = "edit" | "share" | "links";

/** A Vault of another Account that is open here. */
export interface TargetElsewhere {
	accountId: string;
	vaultId: string;
	name: string;
	/** How the person tells that Account from this one. */
	account: string;
}

interface ItemActions {
	/** Opens the dialog for a new Item, in the Vault on the page if there is one. */
	create: (title?: string) => void;
	/** What the open card shows, if that is not the Item itself. */
	view: CardView | undefined;
	/** Turns the open card. */
	show: (view: CardView, item: Item) => void;
	/** Back to the Item, after asking if something would be lost. */
	closeView: () => void;
	/** Holds what somebody has written in the form of the open card. */
	written: { current: Writing | null } | undefined;
	/** Answers when everything is saved, and throws if the form has to stay. */
	saveEdit: (change: ItemChange, files: FileProgress) => Promise<void>;
	/** Core keeps the old one with the Item. Says whether it worked. */
	changePassword: (item: Item, password: string) => Promise<boolean>;
	move: (item: Item, target: RuntimeVaultOption) => Promise<void>;
	/** Copies it there and moves this one to the Trash. */
	moveToAccount: (item: Item, target: TargetElsewhere) => Promise<void>;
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
 * What somebody can do with an Item. The work lives above the lists: a card is gone as soon as its Item
 * has moved, and the answer still has to reach somebody.
 */
export function ItemActionsProvider({ children }: { children: ReactNode }) {
	const { m } = useI18n();
	const toast = useToast();
	const runtime = useRuntimeClient();
	const navigate = useNavigate();
	const { accountId, items, state, vaults, vaultById, sortedVaults } =
		useItems();
	const { vaultId } = useParams({ strict: false }) as { vaultId?: string };
	const [newItem, setNewItem] = useState<{
		title: string;
		written: Writing | null;
	} | null>(null);
	const askAboutKey = useVaultKeyTalk();

	const acceptItem = useAcceptItem();
	const deleteItem = useDeleteItem();
	const restoreItem = useRestoreItem();
	const moveItem = useMoveItem();
	const updateItem = useUpdateItem();
	const toggleFavorite = useToggleFavorite();
	const duplicateItem = useRuntimeMutation({
		accountId: () => accountId,
		mutationFn: (input: DuplicateItemInput, signal) =>
			runtime.duplicateItem(input, { signal }),
	});
	const closeNew = () => setNewItem(null);
	const dropDraft = useDropDraft(accountId);
	const { editor, shared, view, show, turnBack, closeView } =
		useCardView(accountId);
	const leave = useLeave();

	/** Nothing is saved with a key that nobody has confirmed. Once it is cleared up, the work goes on. */
	const askAboutKeys = async (...vaultIds: string[]) => {
		for (const id of new Set(vaultIds)) {
			const vault = vaultById.get(id);
			if (vault?.unconfirmedKeyId && !(await askAboutKey(vault)))
				throw new RuntimeRequestError("CANCELLED", "The key is not confirmed");
		}
	};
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
			// What somebody wrote is saved by now.
			ignoreBlocker: true,
		});
	/** Stays in the Vault on the page if the Item lies there, and shows it among all others if not. */
	const openNew = (targetVaultId: string, itemId: string) =>
		vaultId === targetVaultId
			? openInVault(targetVaultId, itemId)
			: navigate({ to: "/vaults", search: { itemId }, ignoreBlocker: true });

	const send = (item: Item, targetVaultId: string) =>
		moveItem.mutateAsync({
			accountId: item.accountId,
			itemId: item.id,
			targetVaultId,
		});
	/** It has left this page, so the page goes along. A list of everything still has it. */
	const follow = async (item: Item, target: RuntimeVaultOption) => {
		if (vaultId) await openInVault(target.id, item.id);
	};

	const move = async (item: Item, target: RuntimeVaultOption) => {
		const isMoved = await attempt(async () => {
			await askAboutKeys(item.vaultId, target.id);
			await send(item, target.id);
		});
		if (!isMoved) return;
		await follow(item, target);
		toast(m.item_moved({ title: item.title, vault: target.name }), {
			action: {
				label: m.undo(),
				onClick: () => void attempt(() => send(item, item.vaultId)),
			},
		});
	};

	/** It goes on when somebody looks at the other Account meanwhile. Only a Lock ends it. */
	const moveToAccount = async (item: Item, target: TargetElsewhere) => {
		const { title } = item;
		const { account } = target;
		const id = `move-${item.id}`;
		const about = messagesAbout(runtime, [item.accountId, target.accountId]);
		if (!(await attempt(() => askAboutKeys(item.vaultId)))) return;
		about.loading(m.item_moving_to_account({ title, account }), { id });
		try {
			await runtime.moveItemToAccount({
				accountId: item.accountId,
				itemId: item.id,
				targetAccountId: target.accountId,
				targetVaultId: target.vaultId,
			});
			about(m.item_moved_to_account({ title, vault: target.name, account }), {
				id,
			});
		} catch (error) {
			// Whoever has locked meanwhile has to know it too, so this names nothing.
			sayAnywhere.error(
				isCancelled(error) ? m.item_move_interrupted() : errorText(error),
				{ id },
			);
		}
	};

	const actions: ItemActions = {
		create: (title = "") =>
			leave(() => {
				turnBack();
				setNewItem({ title, written: null });
			}),
		view,
		show,
		closeView,
		written: editor.written,
		saveEdit: async (change, files) => {
			const { item } = editor;
			if (item) await askAboutKeys(item.vaultId, change.vaultId);
			const isSaved = await editor.submit(change, files);
			const target = vaultById.get(change.vaultId);
			if (!isSaved || !item || !target || target.id === item.vaultId) return;
			await follow(item, target);
			// There is no way back from here: what somebody wrote for this Vault stays in it.
			const title = change.data?.title.trim() ?? item.title;
			toast(m.item_moved({ title, vault: target.name }));
		},
		changePassword: async (item, password) => {
			let isSaved = false;
			await attempt(async () => {
				await askAboutKeys(item.vaultId);
				const edit = await updateItem.mutateAsync({
					item: item.projection,
					data: { password },
				});
				if (edit.type === "accepted") isSaved = true;
				else
					toast.error(m.unsaved_status(), {
						description: unsavedReason(edit.rejectionCode),
					});
			});
			return isSaved;
		},
		move,
		moveToAccount,
		duplicate: (item) =>
			void attempt(async () => {
				const sourceGuard = item.projection.duplicateSourceGuard;
				if (!sourceGuard) throw new Error(m.error_gone());
				await askAboutKeys(item.vaultId);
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

	const writable = creatableVaults(sortedVaults);
	const newVaultId = (writable.find(({ id }) => id === vaultId) ?? writable[0])
		?.id;

	/** Bittery locked while somebody was writing. The form stands there again as it was. */
	const goOn = useEffectEvent(({ place, vaultId, content }: FormDraft) => {
		if (view !== undefined || newItem) return;
		const kept = readKept(content);
		const now =
			place.type === "item" && items.find(({ id }) => id === place.itemId);
		if (kept.item && now && actions.canWrite(now)) {
			editor.open(kept.item, kept.writing);
			// The form stands where the Item was.
			return void openNew(kept.item.vaultId, now.id);
		}
		const isThere = writable.some(({ id }) => id === vaultId);
		const target = isThere ? vaultId : (newVaultId ?? "");
		const written = kept.item ? kept.writing.asNew(target) : kept.writing;
		setNewItem({ title: "", written });
	});
	const isReady = state === "ready";
	useEffect(() => {
		if (!isReady || accountId === null) return;
		let isHere = true;
		runtime.readDraft(accountId).then(
			(draft) => draft && isHere && goOn(draft),
			() => {},
		);
		return () => {
			isHere = false;
		};
	}, [runtime, accountId, isReady]);
	return (
		<ActionsContext.Provider value={actions}>
			<ItemsWithOpened opened={editor.item} shared={shared}>
				<CreatedLinkProvider>{children}</CreatedLinkProvider>
			</ItemsWithOpened>
			<NewItemDialog
				isOpen={newItem !== null}
				title={newItem?.title ?? ""}
				written={newItem?.written ?? null}
				vaultId={newVaultId ?? ""}
				onClose={closeNew}
				onCreate={async (category, { data, vaultId: targetVaultId }) => {
					if (!data || accountId === null) return null;
					await askAboutKeys(targetVaultId);
					const { itemId } = await acceptItem.accept({
						accountId,
						vaultId: targetVaultId,
						category,
						data,
					});
					// Core does not know which form a new Item comes from.
					dropDraft();
					const title = data.title.trim();
					return { accountId, vaultId: targetVaultId, itemId, title };
				}}
				onDone={(created) => {
					closeNew();
					void openNew(created.vaultId, created.itemId);
					toast(m.item_saved({ title: created.title }));
				}}
				onRefused={() => {
					closeNew();
					toast.error(m.unsaved_status(), { description: m.form_kept_files() });
				}}
			/>
		</ActionsContext.Provider>
	);
}

/** Which side of the card is up. It belongs to the open Item and ends with it. */
function useCardView(accountId: string | null) {
	const dropDraft = useDropDraft(accountId);
	const { openId } = useOpenItem();
	const { m } = useI18n();
	const leave = useLeave();
	const editor = useItemEditor(accountId);
	useLoss(() =>
		editor.item && editor.written?.current?.isChanged
			? {
					title: m.form_leave_title(),
					text: m.form_leave_text({ title: editor.item.title }),
					leave: m.form_leave(),
					stay: m.form_stay(),
					onLeave: dropDraft,
				}
			: null,
	);
	const [turned, setTurned] = useAccountPresentationState<{
		item: Item;
		view: Exclude<CardView, "edit">;
	}>(accountId);
	const isLeftBehind = useIsLeftBehind();
	const turnedId = editor.item?.id ?? turned?.item.id;
	const view: CardView | undefined =
		openId === null || turnedId !== openId
			? undefined
			: editor.item
				? "edit"
				: turned?.view;
	const turnBack = () => {
		editor.close();
		setTurned(null);
	};
	// biome-ignore lint/correctness/useExhaustiveDependencies: only when another card is open, or none
	useEffect(() => {
		if (turnedId && turnedId !== openId) turnBack();
	}, [openId]);
	const closeView = () => leave(turnBack);
	useBackStep(view !== undefined, closeView);
	return {
		editor,
		shared:
			turned?.view === "share" && !isLeftBehind(turned.item)
				? turned.item
				: null,
		view,
		turnBack,
		closeView,
		show: (next: CardView, item: Item) =>
			leave(() =>
				next === "edit" ? editor.open(item) : setTurned({ item, view: next }),
			),
	};
}
