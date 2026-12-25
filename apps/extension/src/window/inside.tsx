import {
	type Item,
	type ItemChange,
	LeaveQuestions,
	useDeleteItem,
	useItemEditor,
	useItems,
	useMoveItem,
	useRestoreItem,
} from "@bittery/app/for-extension";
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
	const { accountId, listedItems, vaultById } = useItems();
	const page = usePageBelow(listedItems);
	const editor = useItemEditor(accountId);
	const moveItem = useMoveItem();
	const deleteItem = useDeleteItem();
	const restoreItem = useRestoreItem();
	const [newIn, setNewIn] = useState<{ vaultId?: string } | null>(null);
	const [makesPassword, setMakesPassword] = useState(false);
	const [setsUp, setSetsUp] = useState(false);

	const save = async (
		item: Item,
		change: ItemChange,
		files: Parameters<typeof editor.submit>[1],
	) => {
		const { vaultId } = change;
		if (!(await editor.submit(change, files)) || vaultId === item.vaultId)
			return;
		await moveItem.mutateAsync({
			accountId: item.accountId,
			itemId: item.id,
			targetVaultId: vaultId,
		});
		const title = change.data?.title.trim() ?? item.title;
		const vault = vaultById.get(vaultId)?.name ?? "";
		toast(m.item_moved({ title, vault }));
	};
	const trash = async ({ accountId, id: itemId, vaultId, title }: Item) => {
		const address = { accountId, itemId, vaultId };
		await deleteItem.mutateAsync(address);
		editor.close();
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
					onSave={(change, files) => save(item, change, files)}
					onTrash={() => void attempt(() => trash(item))}
					onBack={editor.close}
				/>
			)}
			{newIn && (
				<NewLogin
					page={page}
					vaultId={newIn.vaultId}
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
