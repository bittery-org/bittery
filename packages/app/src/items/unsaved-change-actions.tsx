import {
	creatableVaults,
	errorText,
	isCancelled,
	type RuntimeVaultOption,
} from "@bittery/client-runtime/presentation";
import { useRuntimeClient } from "@bittery/client-runtime/react";
import { useI18n } from "@bittery/i18n/react";
import {
	Button,
	Menu,
	MenuContent,
	MenuItem,
	MenuTrigger,
	Question,
} from "@bittery/ui";
import { useState } from "react";
import { useToast } from "../frame/messages";
import { DeleteVaultQuestion } from "../vaults/delete-vault-question";
import { useItems } from "./items-provider";

interface UnsavedChangeActionsProps {
	accountId: string;
	operationId: string;
	/** Whether the person wrote something that exists only here. */
	hasContent: boolean;
	/** The Vault that was not deleted, because more was in it than the person knew. */
	fuller?: RuntimeVaultOption;
}

/** What a person can do with a change that the Server refused. */
export function UnsavedChangeActions({
	accountId,
	operationId,
	hasContent,
	fuller,
}: UnsavedChangeActionsProps) {
	const { m } = useI18n();
	const toast = useToast();
	const client = useRuntimeClient();
	const vaults = creatableVaults(useItems().vaults);
	const [isBusy, setIsBusy] = useState(false);
	const [isAsking, setIsAsking] = useState(false);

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

	if (fuller)
		return (
			<div className="flex shrink-0 flex-wrap gap-2">
				<Button disabled={isBusy} onClick={() => setIsAsking(true)}>
					{m.unsaved_action_ask_again()}
				</Button>
				<Button disabled={isBusy} onClick={discard}>
					{m.unsaved_action_discard()}
				</Button>
				<DeleteVaultQuestion
					vault={fuller}
					isOpen={isAsking}
					wasRefused
					onAccepted={() => void discard()}
					onClose={() => setIsAsking(false)}
				/>
			</div>
		);
	if (!hasContent)
		return (
			<Button disabled={isBusy} onClick={discard}>
				{m.unsaved_action_discard()}
			</Button>
		);
	return (
		<div className="flex shrink-0 flex-wrap gap-2">
			<Menu>
				<MenuTrigger
					disabled={isBusy || vaults.length === 0}
					render={<Button />}
				>
					{m.unsaved_action_save()}
				</MenuTrigger>
				<MenuContent>
					{vaults.map((vault) => (
						<MenuItem key={vault.id} onClick={() => save(vault.id)}>
							{vault.name}
						</MenuItem>
					))}
				</MenuContent>
			</Menu>
			<Question
				trigger={
					<Button disabled={isBusy}>{m.unsaved_action_discard()}</Button>
				}
				title={m.unsaved_discard_title()}
				description={m.unsaved_discard_description()}
				cancelLabel={m.unsaved_discard_cancel()}
				confirmLabel={m.unsaved_action_discard()}
				onConfirm={discard}
				isDangerous
				testId="unsaved-discard-dialog"
			/>
		</div>
	);
}
