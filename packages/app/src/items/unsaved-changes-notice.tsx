import {
	type RuntimeListItem,
	type RuntimeVaultOption,
	unsavedChangeText,
	unsavedReason,
} from "@bittery/client-runtime/presentation";
import type { UnsavedChange } from "@bittery/client-runtime/protocol";
import { useRuntimeSession } from "@bittery/client-runtime/react";
import { useI18n } from "@bittery/i18n/react";
import {
	Button,
	cn,
	Dialog,
	DialogContent,
	DialogDescription,
	DialogHeader,
	DialogTitle,
	DialogTrigger,
	noticeLook,
} from "@bittery/ui";
import { useState } from "react";
import { useItems } from "./items-provider";
import { isNewerHere, itemsIn, NewerItems, useSaveNewer } from "./newer-items";
import { UnsavedChangeActions } from "./unsaved-change-actions";
import { VersionChoice } from "./version-question";

/**
 * Says on every page that the Server refused changes, until the person has decided about them. What
 * they contain is read only when somebody looks.
 */
export function UnsavedChangesNotice() {
	const session = useRuntimeSession();
	const account = session.accounts.find(
		({ accountId }) => accountId === session.accountId,
	);
	const count = session.state === "unlocked" ? account?.unsavedChanges : 0;
	const isShown = Boolean(count);

	return (
		<div
			data-testid="unsaved-changes-notice"
			className={cn(isShown && noticeLook)}
		>
			{/* Always there and never hidden, so a screen reader announces the text when it comes. */}
			<div role="status" className="min-w-0 flex-1 basis-56 text-pretty">
				{Boolean(count) && <NoticeText count={count ?? 0} />}
			</div>
			{isShown && <NoticeButtons />}
		</div>
	);
}

/** What the Server has lost has a reason of its own, and it is no fault of the person. */
function NoticeText({ count }: { count: number }) {
	const { m } = useI18n();
	const newer = useItems().unsaved.filter(isNewerHere);
	const items = itemsIn(newer);
	const others = count - newer.length;
	return (
		<>
			{items > 0 && (
				<>
					<p className="font-medium">
						{items === 1
							? m.newer_title()
							: m.newer_title_plural({ count: items })}
					</p>
					<p className="text-ink-soft">{m.newer_text()}</p>
				</>
			)}
			{others > 0 && (
				<p>
					{others === 1
						? m.unsaved_notice()
						: m.unsaved_notice_plural({ count: others })}
				</p>
			)}
		</>
	);
}

function NoticeButtons() {
	const { m } = useI18n();
	const { accountId, unsaved } = useItems();
	const { save, isBusy, isLeft } = useSaveNewer(accountId);
	const [isOpen, setIsOpen] = useState(false);
	const items = itemsIn(unsaved.filter(isNewerHere));
	return (
		<div className="flex flex-wrap gap-2">
			<UnsavedChangesDialog
				isOpen={isOpen}
				onOpenChange={setIsOpen}
				wasLeft={isLeft}
			/>
			{items > 0 && (
				<Button
					variant="main"
					busy={isBusy && m.form_saving()}
					data-testid="notice-save-newer"
					onClick={() =>
						// What needs an answer first is asked in the dialog.
						void save().then((isDone) => {
							if (!isDone) setIsOpen(true);
						})
					}
				>
					{items === 1 ? m.newer_save() : m.newer_save_all()}
				</Button>
			)}
		</div>
	);
}

/** Where the person decides about every change that was not saved. */
export function UnsavedChangesDialog({
	isOpen,
	onOpenChange,
	wasLeft,
}: {
	isOpen?: boolean;
	onOpenChange?: (isOpen: boolean) => void;
	wasLeft?: boolean;
}) {
	const { m } = useI18n();
	return (
		<Dialog open={isOpen} onOpenChange={onOpenChange}>
			<DialogTrigger render={<Button />}>
				{m.unsaved_notice_action()}
			</DialogTrigger>
			<DialogContent data-testid="unsaved-changes-dialog">
				<DialogHeader>
					<DialogTitle>{m.unsaved_dialog_title()}</DialogTitle>
					<DialogDescription>
						{m.unsaved_dialog_description()}
					</DialogDescription>
				</DialogHeader>
				<UnsavedChanges wasLeft={wasLeft} />
			</DialogContent>
		</Dialog>
	);
}

const byTitle = (one: UnsavedChange, other: UnsavedChange) =>
	(one.items[0]?.title ?? "").localeCompare(
		other.items[0]?.title ?? "",
		undefined,
		{ numeric: true },
	);

/** More rows than this say nothing that the number does not say. */
const SHOWN_ROWS = 30;

function UnsavedChanges({ wasLeft }: { wasLeft?: boolean }) {
	const { m } = useI18n();
	const { accountId, items, unsaved, vaultById } = useItems();
	if (accountId === null) return null;
	const newer = unsaved.filter(isNewerHere).sort(byTitle);
	const others = unsaved.filter((change) => !isNewerHere(change));
	const rows = (changes: readonly UnsavedChange[]) =>
		changes.map((change) => (
			<UnsavedChangeRow
				key={change.operationId}
				accountId={accountId}
				change={change}
				vault={vaultById.get(change.vaultId)}
				asked={items.find(
					({ ownVersion }) => ownVersion?.operationId === change.operationId,
				)}
			/>
		));
	const more = newer.length - SHOWN_ROWS;
	return (
		<>
			{newer.length > 0 && (
				<NewerItems accountId={accountId} changes={newer} wasLeft={wasLeft}>
					<ul className="-mx-3 divide-y border-t">
						{rows(newer.slice(0, SHOWN_ROWS))}
						{more > 0 && (
							<li className="px-3 py-2 text-ink-soft">
								{more === 1
									? m.newer_more()
									: m.newer_more_plural({ count: more })}
							</li>
						)}
					</ul>
				</NewerItems>
			)}
			{others.length > 0 && (
				<ul className="divide-y rounded-in bg-well text-small shadow-well">
					{rows(others)}
				</ul>
			)}
		</>
	);
}

/** An Import can hold hundreds. */
const SHOWN_NAMES = 3;

function UnsavedChangeRow({
	accountId,
	change,
	vault,
	asked,
}: {
	accountId: string;
	change: UnsavedChange;
	vault: RuntimeVaultOption | undefined;
	/** The Item for which the person has to say which version counts. */
	asked: RuntimeListItem | undefined;
}) {
	const { m } = useI18n();
	const count = change.items.length;
	const isAboutVault = count === 0;
	const names = isAboutVault
		? [vault?.name]
		: change.items.map(({ title }) => title);
	const known = names.filter((name) => name != null);
	const more = known.length - SHOWN_NAMES;
	const label = [
		known.slice(0, SHOWN_NAMES).join(", ") + (more > 0 ? ` +${more}` : ""),
		!isNewerHere(change) && unsavedChangeText(change.kind),
		count > 1 && m.unsaved_import_count({ count }),
	];
	return (
		<li
			className="flex flex-wrap items-center justify-between gap-3 px-3 py-2"
			data-testid="unsaved-change"
		>
			<div className="min-w-0 flex-1 basis-56">
				<p className="break-words font-medium">
					{label.filter(Boolean).join(" · ")}
				</p>
				{/* What the Server has lost says it once, above all of its rows. */}
				{!isNewerHere(change) && (
					<p className="text-ink-soft">
						{unsavedReason(change.rejectionCode, change.kind)}
					</p>
				)}
			</div>
			{asked ? (
				<VersionChoice item={asked} />
			) : (
				<UnsavedChangeActions
					accountId={accountId}
					operationId={change.operationId}
					hasContent={change.hasContent}
					fuller={
						change.rejectionCode === "vault_has_changed" ? vault : undefined
					}
				/>
			)}
		</li>
	);
}
