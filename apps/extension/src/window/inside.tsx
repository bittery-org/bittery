import {
	type Item,
	type ItemChange,
	LeaveQuestions,
	useDeleteItem,
	useDropDraft,
	useItemEditor,
	useItems,
	useKeptForm,
	useRestoreItem,
	type Writing,
} from "@bittery/app/for-extension";
import { creatableVaults } from "@bittery/client-runtime/presentation";
import { toast } from "@bittery/ui";
import { Activity, useState } from "react";
import { useI18n } from "@/providers/i18n-provider";
import { attempt } from "./attempt";
import { Generator } from "./generator";
import { Home } from "./home";
import { EditLogin, NewLogin } from "./login-form";
import { usePageBelow } from "./page";
import { Settings } from "./settings";

/** Everything that an unlocked Account shows. A form stands in place of the list, which waits meanwhile. */
export function Inside({
	name,
	onAddAccount,
}: {
	name: string;
	onAddAccount: () => void;
}) {
	const { m } = useI18n();
	const { accountId, listedItems, sortedVaults, vaultById } = useItems();
	const page = usePageBelow(listedItems);
	const editor = useItemEditor(accountId);
	const deleteItem = useDeleteItem();
	const restoreItem = useRestoreItem();
	const [newIn, setNewIn] = useState<{
		vaultId?: string;
		written?: Writing;
	} | null>(null);
	const [makesPassword, setMakesPassword] = useState(false);
	const [setsUp, setSetsUp] = useState(false);
	const dropDraft = useDropDraft(accountId);
	// The window closed while somebody was writing, or Bittery locked.
	useKeptForm({
		isBusy: Boolean(editor.item || newIn || makesPassword || setsUp),
		newVaultId: creatableVaults(sortedVaults)[0]?.id,
		onEdit: editor.open,
		onNew: (written) => setNewIn({ written }),
	});

	const save = async (
		item: Item,
		change: ItemChange,
		files: Parameters<typeof editor.submit>[1],
	) => {
		const { vaultId } = change;
		if (!(await editor.submit(change, files)) || vaultId === item.vaultId)
			return;
		const title = change.data?.title.trim() ?? item.title;
		const vault = vaultById.get(vaultId)?.name ?? "";
		toast(m.item_moved({ title, vault }));
	};
	const trash = async ({ accountId, id: itemId, vaultId, title }: Item) => {
		const address = { accountId, itemId, vaultId };
		await deleteItem.mutateAsync(address);
		editor.close();
		dropDraft();
		toast(m.item_trashed({ title }), {
			action: {
				label: m.undo(),
				onClick: () => void attempt(() => restoreItem.mutateAsync(address)),
			},
		});
	};

	const { item } = editor;
	return (
		<LeaveQuestions>
			<Activity
				mode={item || newIn || makesPassword || setsUp ? "hidden" : "visible"}
			>
				<Home
					name={name}
					page={page}
					onNew={(vaultId) => setNewIn({ vaultId })}
					onEdit={editor.open}
					onMakePassword={() => setMakesPassword(true)}
					onSettings={() => setSetsUp(true)}
					onAddAccount={onAddAccount}
				/>
			</Activity>
			{item && (
				<EditLogin
					item={item}
					written={editor.written}
					onSave={(change, files) => save(item, change, files)}
					onTrash={() => void attempt(() => trash(item))}
					onBack={editor.close}
				/>
			)}
			{newIn && (
				<NewLogin
					page={page}
					vaultId={newIn.vaultId}
					written={newIn.written}
					onBack={() => setNewIn(null)}
				/>
			)}
			{setsUp && <Settings onBack={() => setSetsUp(false)} />}
			{makesPassword && (
				<Generator page={page} onBack={() => setMakesPassword(false)} />
			)}
		</LeaveQuestions>
	);
}
