import { unsavedReason } from "@bittery/client-runtime/presentation";
import type { UnsavedMark } from "@bittery/client-runtime/protocol";
import { IconTriangleAlert as TriangleAlert } from "@bittery/ui/icons";
import { UnsavedChangeActions } from "@/components/unsaved-change-actions";
import { UnsavedChangesDialog } from "@/components/unsaved-changes-notice";
import { useI18n } from "@/providers/i18n-provider";

/** Says at an entry that it was not saved. An Import is decided about as a whole, so not here. */
export function UnsavedItemBar({
	accountId,
	mark,
}: {
	accountId: string;
	mark: UnsavedMark;
}) {
	const { m } = useI18n();
	const isPartOfImport = mark.itemCount > 1;
	return (
		<div
			className="flex shrink-0 flex-wrap items-center gap-2 border-b bg-destructive/8 px-3 py-1.5 text-xs"
			data-testid="item-detail-status-unsaved"
		>
			<TriangleAlert className="size-3.5 shrink-0 text-destructive" />
			<p className="min-w-0 flex-1 basis-56">
				<span className="font-medium text-destructive">
					{m.unsaved_status()}
				</span>{" "}
				{unsavedReason(mark.rejectionCode)}
				{isPartOfImport &&
					` ${m.unsaved_import_part({ count: mark.itemCount })}`}
			</p>
			{isPartOfImport ? (
				<UnsavedChangesDialog />
			) : (
				<UnsavedChangeActions
					accountId={accountId}
					operationId={mark.operationId}
					hasContent
				/>
			)}
		</div>
	);
}
