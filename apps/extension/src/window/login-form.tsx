import {
	draftOf,
	EntryForm,
	type Item,
	type ItemChange,
	Naming,
	newDraft,
	useAcceptItem,
	useEntryForm,
	useItems,
	useWithCodeKey,
} from "@bittery/app/for-extension";
import { creatableVaults } from "@bittery/client-runtime/presentation";
import { Button, toast } from "@bittery/ui";
import { IconTrash } from "@bittery/ui/icons";
import { useEffect, useState } from "react";
import { useI18n } from "@/providers/i18n-provider";
import { attempt } from "./attempt";
import { Page } from "./frame";
import { fillIn, type PageBelow } from "./page";

const look =
	"flex-1 content-start [--form-label:var(--spacing-label)] has-[[data-slot=field-aside]]:[--form-aside:1.875rem]";

/** Without it nothing is suggested. What stays on this computer needs none. */
const HAS_ENCRYPTION = /^https:|^http:\/\/([^/]+\.)?localhost[:/]/;

/** Begins with the page below the window. */
export function NewLogin({
	page,
	vaultId,
	onBack,
}: {
	page: PageBelow | null;
	vaultId?: string;
	onBack: () => void;
}) {
	const { m } = useI18n();
	const { accountId, items, sortedVaults } = useItems();
	const { accept } = useAcceptItem();
	const [naming] = useState(() => new Naming(items));
	const [start] = useState(() => {
		const vaults = creatableVaults(sortedVaults);
		const vault = vaults.find(({ id }) => id === vaultId) ?? vaults[0];
		const draft = newDraft("login", vault?.id ?? "");
		const url = page?.host.replace(/^www\./, "") ?? "";
		const title = naming.nameFor(url);
		return { ...draft, text: { ...draft.text, title, url } };
	});
	const form = useEntryForm({
		start,
		naming,
		known: page ? ["url"] : [],
	});
	const isForPage =
		page?.hasFields &&
		form.draft.text.url === start.text.url &&
		HAS_ENCRYPTION.test(page.address);
	useEffect(() => {
		const first = start.text.title === "" ? "title" : "username";
		document.getElementById(first)?.focus();
	}, [start]);
	return (
		<Page title={m.item_new_login()} onBack={onBack}>
			<EntryForm
				isShort
				form={form}
				testId="window-new-login"
				className={look}
				saveWord={isForPage ? m.window_save_and_fill() : undefined}
				onCancel={onBack}
				onSave={async (finished) => {
					const { data, vaultId } = form.changeOf(finished);
					if (!data || accountId === null) return;
					let itemId = "";
					const isSaved = await attempt(async () => {
						const saved = {
							accountId,
							vaultId,
							category: "login",
							data,
						} as const;
						itemId = (await accept(saved)).itemId ?? "";
					});
					if (!isSaved) return;
					if (isForPage) {
						const { tabId, address } = page;
						const { origin } = new URL(address);
						const place = { tabId, origin, isForeign: false };
						if (
							await fillIn({ ...place, accountId, itemId }).catch(() => false)
						)
							return window.close();
						toast.error(m.window_fill_nothing());
					}
					toast(m.item_saved({ title: data.title }));
					onBack();
				}}
			/>
		</Page>
	);
}

/** What it does goes on after the form is gone, so it is done where the form comes from. */
export function EditLogin(props: EditLoginProps) {
	const whole = useWithCodeKey(props.item);
	return whole && <EditForm {...props} item={whole} />;
}

interface EditLoginProps {
	item: Item;
	onSave: (
		change: ItemChange,
		files: ReturnType<typeof useEntryForm>["files"],
	) => Promise<void>;
	onTrash: () => void;
	onBack: () => void;
}

function EditForm({ item, onSave, onTrash, onBack }: EditLoginProps) {
	const { m } = useI18n();
	const [start] = useState(() => draftOf("login", item.vaultId, item));
	const form = useEntryForm({ start, before: item });
	return (
		<Page title={m.item_edit()} onBack={onBack}>
			<EntryForm
				isShort
				form={form}
				testId="window-edit-login"
				className={look}
				onCancel={onBack}
				onSave={(finished) => onSave(form.changeOf(finished), form.files)}
			>
				<Button
					variant="quiet"
					onClick={onTrash}
					className="-ml-3 justify-self-start"
				>
					<IconTrash />
					{m.item_delete()}
				</Button>
			</EntryForm>
		</Page>
	);
}
