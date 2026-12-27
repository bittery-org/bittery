import {
	type Item,
	type ItemChange,
	LeaveQuestions,
	useDropDraft,
	useItemEditor,
	useItems,
	useKeptForm,
	useTrash,
	type Writing,
} from "@bittery/app/for-extension";
import {
	creatableVaults,
	mapRuntimeItemsProjection,
} from "@bittery/client-runtime/presentation";
import type { BrowserAnswer } from "@bittery/client-runtime/protocol";
import { useI18n } from "@bittery/i18n/react";
import { toast } from "@bittery/ui";
import { Activity, useState } from "react";
import { useWindowTransport, windowRequest } from "./app";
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
	const { trash } = useTrash();
	const transport = useWindowTransport();
	const edit = (item: Item, written: Writing | null = null) => {
		const guard = item.projection.editGuard;
		if (!guard || !accountId) return;
		void windowRequest(transport, { type: "editWindow", guard, accountId })
			.then((reply: BrowserAnswer) => {
				if (reply.type !== "loginEditor") return;
				const [opened] = mapRuntimeItemsProjection({
					accountId,
					replicaRevision: "0",
					items: [
						{
							...item.projection,
							data: { category: "login", data: reply.data },
						},
					],
					vaults: [],
					lastUsed: { items: {}, vaults: {} },
					nextVaultColor: "teal",
				});
				if (opened) editor.open({ ...opened, vault: item.vault }, written);
			})
			.catch(() => toast.error(m.window_changed()));
	};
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
		onEdit: edit,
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
	const moveToTrash = async (item: Item) => {
		const isThere = await trash(item);
		if (isThere) {
			editor.close();
			dropDraft();
		}
		return isThere;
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
					onEdit={edit}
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
					onTrash={() => moveToTrash(item)}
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
