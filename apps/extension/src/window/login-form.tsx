import {
	draftOf,
	EntryForm,
	type Item,
	type ItemChange,
	newDraft,
	useAcceptItem,
	useAttempt,
	useChangeLoss,
	useDropDraft,
	useEntryForm,
	useItems,
	useLeave,
	useNewItemLoss,
	type Writing,
} from "@bittery/app/for-extension";
import { creatableVaults } from "@bittery/client-runtime/presentation";
import { useI18n } from "@bittery/i18n/react";
import { Button, cn, toast } from "@bittery/ui";
import { IconTrash } from "@bittery/ui/icons";
import { useEffect, useState } from "react";
import { surface } from "@/look/surface";
import { Page } from "./frame";
import { fillIn, hasFieldsFor, type PageBelow } from "./page";

const look = {
	className:
		"flex flex-1 flex-col px-4 [--form-label:7rem] [--sheet-inset:1rem] has-[[data-slot=field-aside]]:[--form-aside:2rem] [&_[data-slot=dialog-footer]]:pb-4",
	linesClassName: cn(
		surface,
		"-mx-1 mb-auto grid gap-2 p-3 pl-4 [&_label]:text-ink-soft [&_small]:text-ink-soft",
	),
};

/** Any click beside the window closes it, so nothing waits for somebody to pause. */
const AT_ONCE = 0;

/** Begins with the page below the window. */
export function NewLogin({
	page,
	vaultId,
	written = null,
	onBack,
}: {
	page: PageBelow | null;
	vaultId?: string;
	/** What somebody had written before the window closed. */
	written?: Writing | null;
	onBack: () => void;
}) {
	const { m } = useI18n();
	const { accountId, sortedVaults } = useItems();
	const { accept } = useAcceptItem();
	const website = page?.host.replace(/^www\./, "") ?? "";
	const [start] = useState(() => {
		const vaults = creatableVaults(sortedVaults);
		const vault = vaults.find(({ id }) => id === vaultId) ?? vaults[0];
		const draft = newDraft("login", vault?.id ?? "");
		return { ...draft, text: { ...draft.text, url: website } };
	});
	const [kept] = useState({ current: written });
	const form = useEntryForm({
		accountId: accountId ?? "",
		start,
		known: page ? ["url"] : [],
		kept,
		outlivesLock: null,
		keepAfterMs: AT_ONCE,
	});
	const dropDraft = useDropDraft(accountId);
	useNewItemLoss(form.isChanged, dropDraft);
	const leave = useLeave();
	const back = () => !form.isSaving && leave(onBack);
	const isForPage =
		page?.hasEncryption &&
		hasFieldsFor(page, {
			category: "login",
			hasTotp: form.draft.text.totpSecret.trim() !== "",
		}) &&
		form.draft.text.url === website;
	/** The page has a name, so the next question is who signs in there. */
	const hasName = form.start.text.title !== "";
	useEffect(() => {
		document.getElementById(hasName ? "username" : "title")?.focus();
	}, [hasName]);
	return (
		<Page title={m.item_new_login()} onBack={back}>
			<EntryForm
				isShort
				form={form}
				testId="window-new-login"
				{...look}
				saveWord={isForPage ? m.window_save_and_fill() : undefined}
				onCancel={back}
				onSave={async (finished) => {
					const { data, vaultId } = form.changeOf(finished);
					if (!data || accountId === null) return;
					const { itemId } = await accept({
						accountId,
						vaultId,
						category: "login",
						data,
					});
					dropDraft();
					if (isForPage) {
						const { tabId, address } = page;
						const { origin } = new URL(address);
						const place = {
							tabId,
							origin,
							isForeign: false,
							documentId: page.documentId,
							url: address,
						};
						if (
							await fillIn({ ...place, accountId, itemId }).catch(() => false)
						)
							return window.close();
						toast.error(m.window_fill_nothing());
					}
					toast(m.item_saved({ title: data.title.trim() }));
					onBack();
				}}
			/>
		</Page>
	);
}

/** What it does goes on after the form is gone, so it is done where the form comes from. */
export function EditLogin(props: EditLoginProps) {
	const whole = props.item;
	return whole && <EditForm {...props} item={whole} opened={props.item} />;
}

interface EditLoginProps {
	item: Item;
	/** Holds what somebody has written in the form so far. */
	written: { current: Writing | null } | undefined;
	onSave: (
		change: ItemChange,
		files: ReturnType<typeof useEntryForm>["files"],
	) => Promise<void>;
	/** Whether it is in the trash now. Then this form is gone. */
	onTrash: () => Promise<boolean>;
	onBack: () => void;
}

function EditForm({
	item,
	opened,
	written,
	onSave,
	onTrash,
	onBack,
}: EditLoginProps & { opened: Item }) {
	const { m } = useI18n();
	const [start] = useState(() => draftOf("login", item.vaultId, item));
	const form = useEntryForm({
		accountId: item.accountId,
		start,
		before: item,
		kept: written,
		outlivesLock: opened,
		keepAfterMs: AT_ONCE,
	});
	useChangeLoss(
		form.isChanged && (item.title || m.untitled()),
		useDropDraft(item.accountId),
	);
	const leave = useLeave();
	const trashing = useAttempt();
	const isBusy = form.isSaving || trashing.isRunning;
	const back = () => !isBusy && leave(onBack);
	const trash = () =>
		leave(
			() =>
				void trashing.run(async () => {
					await onTrash();
				}),
		);
	return (
		<Page title={m.item_edit()} onBack={back}>
			<EntryForm
				isShort
				form={form}
				testId="window-edit-login"
				{...look}
				onCancel={back}
				onSave={(finished) => onSave(form.changeOf(finished), form.files)}
				aside={
					<Button
						variant="quiet"
						onClick={trash}
						disabled={isBusy}
						className="-ml-0.75"
					>
						<IconTrash />
						{m.item_delete()}
					</Button>
				}
			/>
		</Page>
	);
}
