import { RuntimeRequestError } from "@bittery/client-runtime/client";
import {
	errorText,
	isCancelled,
	isConnectionRequired,
} from "@bittery/client-runtime/presentation";
import { useRuntimeAccountIdentity } from "@bittery/client-runtime/react";
import { useI18n } from "@bittery/i18n/react";
import type { ItemCategory } from "@bittery/shared/types";
import {
	Button,
	cn,
	Dialog,
	DialogContent,
	DialogFooter,
	DialogHeader,
	DialogTitle,
	Menu,
	MenuChoice,
	MenuContent,
	MenuTrigger,
} from "@bittery/ui";
import {
	IconChevronDown,
	IconCreditCard,
	IconFileText,
	IconGlobe,
	IconIdCard,
	IconPaperclip,
	IconSmartphone,
} from "@bittery/ui/icons";
import { type ReactNode, useState } from "react";
import { useLeave, useLoss } from "../frame/leaving";
import { useUploadFile } from "../runtime/use-runtime-item-attachments";
import { type Draft, type FileChanges, newDraft } from "./entry/draft";
import { EntryForm } from "./entry/entry-form";
import { useDropDraft } from "./entry/kept-draft";
import { type ItemChange, useEntryForm } from "./entry/use-entry-form";
import type { Writing } from "./entry/writing";
import { kindName } from "./item-kind";
import { useItems } from "./items-provider";

interface CreatedItem {
	accountId: string;
	vaultId: string;
	itemId: string;
	title: string;
}
type NewFile = FileChanges["added"][number];

interface NewItemProps {
	/** What somebody was looking for and did not find. */
	title: string;
	vaultId: string;
	/** What somebody had written before Bittery locked. */
	written: Writing | null;
	/** Answers with nothing if the form has to stay. */
	onCreate: (
		category: ItemCategory,
		change: ItemChange,
	) => Promise<CreatedItem | null>;
	/** The Item is there, with every file that somebody still wants. */
	onDone: (created: CreatedItem) => void;
	/** The Server has refused the Item, so its files have no place either. */
	onRefused: () => void;
}

/** For an Item that has no row yet. */
export function NewItemDialog({
	isOpen,
	onClose,
	...props
}: NewItemProps & { isOpen: boolean; onClose: () => void }) {
	const leave = useLeave();
	return (
		<Dialog open={isOpen} onOpenChange={(open) => !open && leave(onClose)}>
			<DialogContent
				data-testid="new-item-dialog"
				initialFocus={() => document.getElementById("title")}
				className="[--form-label:7rem]"
			>
				<NewItem {...props} onCancel={() => leave(onClose)} />
			</DialogContent>
		</Dialog>
	);
}

function NewItem({
	title,
	vaultId,
	written,
	onCreate,
	onDone,
	onRefused,
	onCancel,
}: NewItemProps & { onCancel: () => void }) {
	const { m } = useI18n();
	const me = useRuntimeAccountIdentity();
	const { accountId } = useItems();
	const dropDraft = useDropDraft(accountId);
	const [start] = useState((): Draft => {
		const draft = newDraft("login", vaultId, title);
		const cardholderName = me?.name ?? "";
		return { ...draft, text: { ...draft.text, cardholderName } };
	});
	const uploadFile = useUploadFile();
	const [left, setLeft] = useState<{
		created: CreatedItem;
		files: readonly NewFile[];
		problem: string;
	} | null>(null);
	const [kept] = useState({ current: written });
	const form = useEntryForm({
		accountId: accountId ?? "",
		start,
		kept,
		// Once it is saved, only its files are missing.
		outlivesLock: left ? undefined : null,
	});
	useLoss(
		form.isChanged && !left
			? {
					title: m.form_new_leave_title(),
					text: m.form_new_leave_text(),
					leave: m.form_leave(),
					stay: m.form_stay(),
					onLeave: dropDraft,
				}
			: null,
	);
	const { draft } = form;
	/** The Item does not wait for its files. Whatever does not arrive stays here for another try. */
	const sendFiles = async (created: CreatedItem, files: readonly NewFile[]) => {
		const { accountId, vaultId, itemId } = created;
		for (const [sent, { name, file }] of files.entries()) {
			try {
				const upload = { accountId, vaultId, itemId, name, file };
				await uploadFile.mutateAsync(upload);
			} catch (error) {
				if (isCancelled(error)) return;
				if (isRefused(error)) return onRefused();
				const problem = isUnreachable(error)
					? m.files_left_offline()
					: errorText(error);
				return setLeft({ created, files: files.slice(sent), problem });
			}
		}
		onDone(created);
	};
	if (left)
		return (
			<FilesLeft
				{...left}
				onSend={() => sendFiles(left.created, left.files)}
				onGoWithout={() => onDone(left.created)}
			/>
		);
	return (
		<>
			<DialogHeader>
				<DialogTitle className="flex h-6 items-center phone:h-15">
					<KindChoice
						kind={draft.category}
						onChoose={form.chooseKind}
						isDisabled={form.isSaving}
					/>
				</DialogTitle>
			</DialogHeader>
			<EntryForm
				form={form}
				testId="new-item-form"
				// "Personalausweis" is the longest word beside a field.
				className={cn(
					draft.category === "identity" && "[--form-label:7.75rem]",
				)}
				onCancel={onCancel}
				onSave={async (finished) => {
					const change = form.changeOf(finished);
					const created = await onCreate(finished.category, change);
					if (created) await sendFiles(created, change.files.added);
				}}
			>
				{form.isMissingSome && (
					<p role="status" className="text-pretty text-ink-soft text-small">
						{m.form_kind_hides()}
					</p>
				)}
			</EntryForm>
		</>
	);
}

/** An upload waits for the Item to arrive, and says after a while that it does not. */
const isUnreachable = (error: unknown) =>
	isConnectionRequired(error) ||
	(error instanceof RuntimeRequestError &&
		error.code === "RETRYABLE_TRANSPORT");

/** The Server has refused the Item, now or since the last try. */
const isRefused = (error: unknown) =>
	error instanceof RuntimeRequestError &&
	["NOT_APPLIED", "AUTHORITY_MISSING"].includes(error.code);

/** The Item is saved, and a file of it is not. Nobody should find that out later. */
function FilesLeft({
	created,
	files,
	problem,
	onSend,
	onGoWithout,
}: {
	created: CreatedItem;
	files: readonly NewFile[];
	problem: string;
	onSend: () => Promise<void>;
	onGoWithout: () => void;
}) {
	const { m } = useI18n();
	const [isSending, setIsSending] = useState(false);
	useLoss({
		title: m.files_left_leave_title(),
		text: m.files_left_leave_text(),
		leave: m.files_left_without(),
		stay: m.form_stay(),
	});
	const { title } = created;
	return (
		<>
			<DialogHeader>
				<DialogTitle className="pr-6">
					{files.length === 1
						? m.files_left_title({ title })
						: m.files_left_title_many({ title, count: files.length })}
				</DialogTitle>
			</DialogHeader>
			<div role="alert" data-testid="files-left" className="phone:flex-1">
				<p className="text-pretty text-ink-soft">{problem}</p>
				<ul className="mt-3 grid gap-1.5">
					{files.map(({ id, name }) => (
						<li
							key={id}
							className="flex items-center gap-2.5 [&_svg]:text-symbol"
						>
							<IconPaperclip />
							<span className="min-w-0 [overflow-wrap:anywhere]">{name}</span>
						</li>
					))}
				</ul>
			</div>
			<DialogFooter>
				<Button onClick={onGoWithout} disabled={isSending}>
					{m.files_left_without()}
				</Button>
				<Button
					autoFocus
					variant="main"
					busy={isSending && m.files_left_sending()}
					onClick={() => {
						setIsSending(true);
						void onSend().finally(() => setIsSending(false));
					}}
				>
					{m.files_left_again()}
				</Button>
			</DialogFooter>
		</>
	);
}

const kinds: Record<ItemCategory, ReactNode> = {
	login: <IconGlobe />,
	"secure-note": <IconFileText />,
	"credit-card": <IconCreditCard />,
	identity: <IconIdCard />,
	totp: <IconSmartphone />,
};

/** The title says what is being made, and lets somebody make something else. */
function KindChoice({
	kind,
	onChoose,
	isDisabled,
}: {
	kind: ItemCategory;
	onChoose: (kind: ItemCategory) => void;
	isDisabled: boolean;
}) {
	const { m } = useI18n();
	const title: Record<ItemCategory, string> = {
		login: m.item_new_login(),
		"secure-note": m.item_new_note(),
		"credit-card": m.item_new_card(),
		identity: m.item_new_identity(),
		totp: m.item_new_authenticator(),
	};
	const others = (["login", "secure-note", "credit-card"] as const)
		.filter((other) => other !== kind)
		.slice(0, 2);
	return (
		<Menu>
			<MenuTrigger
				title={m.item_new_other()}
				disabled={isDisabled}
				data-testid="kind-choice"
				className="-ml-2.5 inline-flex h-9 max-w-full items-center gap-1.5 rounded-full px-2.5 transition-colors hover:bg-hover data-popup-open:bg-hover"
			>
				<span className="shrink-0">{title[kind]}</span>
				<span className="ml-0.5 truncate font-normal text-ink-quiet text-small tracking-normal">
					{m.item_new_or({
						first: kindName[others[0] ?? "login"](m),
						second: kindName[others[1] ?? "login"](m),
					})}
				</span>
				<IconChevronDown className="text-ink-quiet" />
			</MenuTrigger>
			<MenuContent>
				<MenuChoice
					value={kind}
					onChange={onChoose}
					options={(Object.keys(kinds) as ItemCategory[]).map((value) => ({
						value,
						label: kindName[value](m),
						sign: kinds[value],
					}))}
				/>
			</MenuContent>
		</Menu>
	);
}
