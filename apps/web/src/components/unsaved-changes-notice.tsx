import {
	findRuntimeVault,
	unsavedChangeText,
	unsavedReason,
} from "@bittery/client-runtime/presentation";
import type { UnsavedChange } from "@bittery/client-runtime/protocol";
import {
	useRuntimeItemsView,
	useRuntimeSession,
} from "@bittery/client-runtime/react";
import {
	Button,
	Dialog,
	DialogContent,
	DialogDescription,
	DialogHeader,
	DialogTitle,
	DialogTrigger,
} from "@bittery/ui";
import { UnsavedChangeActions } from "@/components/unsaved-change-actions";
import { useI18n } from "@/providers/i18n-provider";

/**
 * Says on every page that the Server refused changes, until the person has decided about them. What
 * they contain is read only when somebody looks.
 */
export function UnsavedChangesNotice() {
	const { m } = useI18n();
	const session = useRuntimeSession();
	const account = session.accounts.find(
		({ accountId }) => accountId === session.accountId,
	);
	const count = session.state === "unlocked" ? account?.unsavedChanges : 0;
	const isShown = Boolean(count);

	return (
		<div
			data-testid="unsaved-changes-notice"
			className={
				isShown
					? "flex min-h-11 shrink-0 flex-wrap items-center gap-x-3 gap-y-2 border-b bg-warning/10 py-1.5 pr-3 pl-14 text-sm"
					: undefined
			}
		>
			{/* Always there and never hidden, so a screen reader announces the text when it comes. */}
			<p role="status" className="min-w-0 flex-1 basis-56">
				{!count
					? null
					: count === 1
						? m.unsaved_notice()
						: m.unsaved_notice_plural({ count })}
			</p>
			{isShown && <UnsavedChangesDialog />}
		</div>
	);
}

/** Where the person decides about every change that was not saved. */
export function UnsavedChangesDialog() {
	const { m } = useI18n();
	return (
		<Dialog>
			<DialogTrigger asChild>
				<Button size="sm" variant="outline">
					{m.unsaved_notice_action()}
				</Button>
			</DialogTrigger>
			<DialogContent data-testid="unsaved-changes-dialog">
				<DialogHeader>
					<DialogTitle>{m.unsaved_dialog_title()}</DialogTitle>
					<DialogDescription>
						{m.unsaved_dialog_description()}
					</DialogDescription>
				</DialogHeader>
				<UnsavedChanges />
			</DialogContent>
		</Dialog>
	);
}

function UnsavedChanges() {
	const { accountId, unsaved, vaults } = useRuntimeItemsView();
	if (accountId === null) return null;
	return (
		<ul className="max-h-[60vh] divide-y overflow-y-auto rounded-lg border bg-card text-sm">
			{unsaved.map((change) => (
				<UnsavedChangeRow
					key={change.operationId}
					accountId={accountId}
					change={change}
					vaultName={findRuntimeVault(vaults, change.vaultId)?.name}
				/>
			))}
		</ul>
	);
}

/** An Import can hold hundreds. */
const SHOWN_NAMES = 3;

function UnsavedChangeRow({
	accountId,
	change,
	vaultName,
}: {
	accountId: string;
	change: UnsavedChange;
	vaultName: string | undefined;
}) {
	const { m } = useI18n();
	const count = change.items.length;
	const isAboutVault = count === 0;
	const names = isAboutVault
		? [vaultName]
		: change.items.map(({ title }) => title);
	const known = names.filter((name) => name != null);
	const more = known.length - SHOWN_NAMES;
	const label = [
		known.slice(0, SHOWN_NAMES).join(", ") + (more > 0 ? ` +${more}` : ""),
		unsavedChangeText(change.kind),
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
				<p className="text-muted-foreground">
					{unsavedReason(change.rejectionCode, change.kind)}
				</p>
			</div>
			<UnsavedChangeActions
				accountId={accountId}
				operationId={change.operationId}
				hasContent={change.hasContent}
			/>
		</li>
	);
}
