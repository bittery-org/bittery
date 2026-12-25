import { errorText, isCancelled } from "@bittery/client-runtime/presentation";
import { useI18n } from "@bittery/i18n/react";
import {
	Button,
	IconButton,
	LoadingRows,
	Question,
	QuietPlace,
	Row,
} from "@bittery/ui";
import { IconTrash } from "@bittery/ui/icons";
import { useMemo, useState } from "react";
import { useToast } from "../frame/messages";
import { useItemActions } from "../items/item-actions";
import { ItemTile } from "../items/item-tile";
import { type Item, useItems } from "../items/items-provider";
import { accountOf } from "../items/steps";
import { usePermanentDeleteItem } from "../runtime/use-runtime-item-mutations";
import { AsideRows, AsideTitle, asideColumns } from "./aside-page";
import { daysInTrash, daysLeft } from "./trash-days";

/** Deleted Items, until somebody brings them back, deletes them for good, or the Server does. */
export function TrashPage() {
	const { m } = useI18n();
	const { trashedItems, state } = useItems();
	const { canWrite } = useItemActions();
	/** One of them, or all. */
	const [doomed, setDoomed] = useState<readonly Item[]>([]);
	const items = useMemo(
		() =>
			[...trashedItems].sort((a, b) =>
				(b.deletedAt ?? "").localeCompare(a.deletedAt ?? ""),
			),
		[trashedItems],
	);
	if (state === "loading") return <LoadingRows label={m.items_loading()} />;
	const isEmpty = items.length === 0;
	/** Whoever only reads a Vault takes nothing out of it, also not out of its Trash. */
	const own = items.filter(canWrite);
	return (
		<>
			<AsideTitle title={m.trash()}>
				{own.length > 0 && (
					<Button
						onClick={() => setDoomed(own)}
						data-testid="empty-trash-button"
					>
						<IconTrash />
						{m.trash_empty()}
					</Button>
				)}
			</AsideTitle>
			{isEmpty ? (
				<QuietPlace sign={<IconTrash />}>{m.trash_nothing()}</QuietPlace>
			) : (
				<AsideRows
					title={m.trash()}
					lead={m.trash_lead()}
					className="[--spacing-row:3.25rem] phone:[--spacing-row:4.5rem]"
				>
					{items.map((item) => (
						<TrashRow
							key={item.id}
							item={item}
							onDelete={() => setDoomed([item])}
						/>
					))}
				</AsideRows>
			)}
			<DeleteQuestion
				items={doomed}
				kept={items.length - own.length}
				onClose={() => setDoomed([])}
			/>
		</>
	);
}

function TrashRow({ item, onDelete }: { item: Item; onDelete: () => void }) {
	const { m } = useI18n();
	const { vaultById } = useItems();
	const { restore, canWrite } = useItemActions();
	const vault = vaultById.get(item.vaultId)?.name;
	const title = item.title || m.untitled();
	const days = daysInTrash(item.deletedAt);
	const left = daysLeft(item.deletedAt);
	const gone =
		days === 0
			? m.trash_gone_today()
			: days === 1
				? m.trash_gone_yesterday()
				: m.trash_gone_days({ count: days });
	const leftWord =
		left > 1
			? m.trash_left_days({ count: left })
			: left === 1
				? m.trash_left_day()
				: m.trash_left_none();
	return (
		<Row
			id={item.id}
			testId="trash-row"
			picture={<ItemTile item={item} />}
			title={
				<>
					{title}
					{vault && (
						<span className="font-normal text-ink-quiet phone:hidden">
							{" "}
							{m.trash_in({ vault })}
						</span>
					)}
				</>
			}
			titleText={title}
			columns={asideColumns}
			detail={
				<>
					<span className="block truncate leading-4.5 phone:hidden">
						{accountOf(item)}
					</span>
					<span className="hidden truncate leading-4.5 phone:block">
						{vault}
					</span>
					<span className="block truncate text-ink-quiet text-tiny leading-4 phone:leading-4.5">
						<span className="phone:hidden">{gone}, </span>
						{leftWord}
					</span>
				</>
			}
			actions={
				canWrite(item) && (
					<span className="relative flex items-center gap-1 phone:-mr-2 phone:gap-2">
						<Button
							variant="quiet"
							aria-label={m.trash_restore_named({ title })}
							data-testid="trash-restore-button"
							data-item-id={item.id}
							onClick={() => void restore(item)}
							className="phone:h-11 phone:px-2"
						>
							{m.restore()}
						</Button>
						<IconButton
							label={m.delete_for_good_named({ title })}
							data-testid="trash-delete-button"
							data-item-id={item.id}
							onClick={onDelete}
							className="text-ink-quiet phone:size-11"
						>
							<IconTrash />
						</IconButton>
					</span>
				)
			}
		/>
	);
}

/** Nobody can take this back, so it is asked, for one Item and for all of them. */
function DeleteQuestion({
	items,
	kept,
	onClose,
}: {
	items: readonly Item[];
	/** How many stay when somebody empties the Trash. */
	kept: number;
	onClose: () => void;
}) {
	const { m } = useI18n();
	const toast = useToast();
	const deleteForGood = usePermanentDeleteItem();
	const [isDeleting, setIsDeleting] = useState(false);
	// The words stay while the question goes away.
	const [asked, setAsked] = useState(items);
	if (items.length > 0 && items !== asked) setAsked(items);
	const [first] = asked;
	const isAll = asked.length > 1;
	const run = async () => {
		setIsDeleting(true);
		let deleted = 0;
		let problem: unknown;
		for (const { id, vaultId, accountId } of items)
			try {
				await deleteForGood.mutateAsync({ itemId: id, vaultId, accountId });
				deleted += 1;
			} catch (error) {
				// The Account is locked, and nothing more happens.
				if (isCancelled(error)) return setIsDeleting(false);
				problem ??= error;
			}
		setIsDeleting(false);
		if (problem) {
			toast.error(errorText(problem), {
				description:
					deleted > 1 ? m.trash_deleted_many({ count: deleted }) : undefined,
			});
			if (deleted === 0) return;
		} else
			toast(
				!isAll
					? m.deleted_for_good()
					: kept > 0
						? m.trash_deleted_many({ count: deleted })
						: m.trash_emptied(),
			);
		onClose();
	};
	return (
		<Question
			open={items.length > 0}
			onOpenChange={(open) => !open && onClose()}
			title={
				isAll
					? m.trash_empty_title()
					: m.trash_delete_question({ title: first?.title || m.untitled() })
			}
			description={
				isAll
					? [
							m.trash_empty_text({ count: asked.length }),
							kept === 1
								? m.trash_kept_one()
								: kept > 1 && m.trash_kept({ count: kept }),
						]
							.filter(Boolean)
							.join(" ")
					: m.trash_delete_text()
			}
			cancelLabel={m.cancel()}
			confirmLabel={m.delete_for_good()}
			isDangerous
			staysOpen
			busy={isDeleting && m.trash_deleting()}
			testId="delete-for-good-question"
			onConfirm={() => void run()}
		/>
	);
}
