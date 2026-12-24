import { unsavedReason } from "@bittery/client-runtime/presentation";
import type { UnsavedMark } from "@bittery/client-runtime/protocol";
import { useI18n } from "@bittery/i18n/react";
import { UnsavedChangeActions } from "./unsaved-change-actions";
import { UnsavedChangesDialog } from "./unsaved-changes-notice";

/**
 * Says in a card that this change was not saved, until somebody has said what becomes of it. An Import
 * is decided about as a whole, so not here.
 */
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
			role="alert"
			className="-mx-inset mb-3 flex flex-wrap items-center gap-3 rounded-in bg-quiet p-inset phone:mx-0 phone:mb-4 phone:px-4 phone:py-3.5"
			data-testid="item-detail-status-unsaved"
		>
			<p className="min-w-0 flex-1 basis-56 text-pretty">
				<b className="font-medium text-danger-ink">{m.unsaved_status()}.</b>{" "}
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
