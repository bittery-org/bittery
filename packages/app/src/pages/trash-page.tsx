import { errorText } from "@bittery/client-runtime/presentation";
import { useAccountPresentationState } from "@bittery/client-runtime/react";
import { formatDate } from "@bittery/i18n/format/browser";
import { useI18n } from "@bittery/i18n/react";
import {
	Button,
	IconButton,
	LoadingRows,
	Paper,
	Question,
	QuietPlace,
	Row,
	toast,
} from "@bittery/ui";
import { IconTrash } from "@bittery/ui/icons";
import { useMemo } from "react";
import { useItemActions } from "../items/item-actions";
import { ItemTile } from "../items/item-tile";
import { type Item, useItems } from "../items/items-provider";
import { usePermanentDeleteItem } from "../runtime/use-runtime-item-mutations";

/** Deleted Items, until somebody brings them back or deletes them for good. */
export function TrashPage() {
	const { m } = useI18n();
	const { trashedItems, state, accountId, vaultById } = useItems();
	const { restore } = useItemActions();
	const deleteForever = usePermanentDeleteItem();
	const [doomed, setDoomed] = useAccountPresentationState<Item>(accountId);
	const items = useMemo(
		() =>
			[...trashedItems].sort((a, b) =>
				(b.deletedAt ?? "").localeCompare(a.deletedAt ?? ""),
			),
		[trashedItems],
	);
	const deleteItem = async ({ id, vaultId, accountId }: Item) => {
		try {
			await deleteForever.mutateAsync({ itemId: id, vaultId, accountId });
			toast(m.vaults_trash_toast_permanent_delete_success());
		} catch (error) {
			toast.error(errorText(error));
		}
	};

	if (state === "loading") return <LoadingRows label={m.items_loading()} />;
	return (
		<>
			<h1 className="mt-3 mb-3 flex min-h-9 items-center px-inset font-semibold text-title leading-[1.3] tracking-title">
				{m.trash()}
			</h1>
			{items.length === 0 ? (
				<QuietPlace sign={<IconTrash />} title={m.vaults_trash_empty_title()}>
					{m.vaults_trash_empty_description()}
				</QuietPlace>
			) : (
				<Paper aria-label={m.trash()}>
					{items.map((item) => {
						const title = item.title || m.vaults_trash_item_untitled();
						return (
							<Row
								key={item.id}
								id={item.id}
								picture={<ItemTile item={item} />}
								title={title}
								detail={[
									vaultById.get(item.vaultId)?.name,
									item.deletedAt &&
										m.trash_deleted_on({
											date: formatDate(new Date(item.deletedAt), {
												day: "numeric",
												month: "long",
											}),
										}),
								]
									.filter(Boolean)
									.join(" · ")}
								actions={
									<span className="-mr-1.5 flex items-center gap-1">
										<Button
											variant="quiet"
											aria-label={m.trash_restore_named({ title })}
											data-testid="trash-restore-button"
											data-item-id={item.id}
											onClick={() => void restore(item)}
										>
											{m.restore()}
										</Button>
										<IconButton
											label={m.vaults_trash_item_action_delete_forever()}
											disabled={deleteForever.isPending}
											data-testid="trash-delete-forever-button"
											data-item-id={item.id}
											onClick={() => setDoomed(item)}
										>
											<IconTrash />
										</IconButton>
									</span>
								}
							/>
						);
					})}
				</Paper>
			)}
			<Question
				open={doomed !== null}
				onOpenChange={(open) => !open && setDoomed(null)}
				title={m.trash_delete_question({ title: doomed?.title ?? "" })}
				description={m.trash_delete_text()}
				cancelLabel={m.cancel()}
				confirmLabel={m.vaults_trash_delete_dialog_action_confirm()}
				isDangerous
				onConfirm={() => doomed && void deleteItem(doomed)}
			/>
		</>
	);
}
