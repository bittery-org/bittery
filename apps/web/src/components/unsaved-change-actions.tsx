import {
	creatableVaults,
	errorText,
	isCancelled,
} from "@bittery/client-runtime/presentation";
import {
	useRuntimeClient,
	useRuntimeItemsView,
} from "@bittery/client-runtime/react";
import {
	Button,
	ConfirmDialog,
	DropdownMenu,
	DropdownMenuContent,
	DropdownMenuItem,
	DropdownMenuTrigger,
	toast,
} from "@bittery/ui";
import { useState } from "react";
import { useI18n } from "@/providers/i18n-provider";

interface UnsavedChangeActionsProps {
	accountId: string;
	operationId: string;
	/** Whether the person wrote something that exists only here. */
	hasContent: boolean;
}

/** What a person can do with a change that the Server refused. */
export function UnsavedChangeActions({
	accountId,
	operationId,
	hasContent,
}: UnsavedChangeActionsProps) {
	const { m } = useI18n();
	const client = useRuntimeClient();
	const vaults = creatableVaults(useRuntimeItemsView().vaults);
	const [isBusy, setIsBusy] = useState(false);

	// The change leaves the page before the answer arrives, and these buttons with it. The request
	// is not tied to them, or the person would never learn how it ended.
	const run = async (work: () => Promise<void>) => {
		setIsBusy(true);
		try {
			await work();
		} catch (error) {
			if (!isCancelled(error)) toast.error(errorText(error));
		} finally {
			setIsBusy(false);
		}
	};
	const save = (vaultId: string) =>
		run(async () => {
			await client.saveUnsavedChange({ accountId, operationId, vaultId });
			toast.success(m.unsaved_toast_saved());
		});
	const discard = () =>
		run(() => client.dismissUnsavedChange({ accountId, operationId }));

	if (!hasContent)
		return (
			<Button size="sm" variant="outline" disabled={isBusy} onClick={discard}>
				{m.unsaved_action_discard()}
			</Button>
		);
	return (
		<div className="flex shrink-0 flex-wrap gap-2">
			<DropdownMenu>
				<DropdownMenuTrigger asChild>
					<Button
						size="sm"
						variant="outline"
						disabled={isBusy || vaults.length === 0}
					>
						{m.unsaved_action_save()}
					</Button>
				</DropdownMenuTrigger>
				<DropdownMenuContent>
					{vaults.map((vault) => (
						<DropdownMenuItem key={vault.id} onClick={() => save(vault.id)}>
							{vault.name}
						</DropdownMenuItem>
					))}
				</DropdownMenuContent>
			</DropdownMenu>
			<ConfirmDialog
				trigger={
					<Button size="sm" variant="outline" disabled={isBusy}>
						{m.unsaved_action_discard()}
					</Button>
				}
				title={m.unsaved_discard_title()}
				description={m.unsaved_discard_description()}
				cancelLabel={m.unsaved_discard_cancel()}
				confirmLabel={m.unsaved_action_discard()}
				onConfirm={discard}
				destructive
				testId="unsaved-discard-dialog"
			/>
		</div>
	);
}
