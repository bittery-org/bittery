import {
	creatableVaults,
	errorText,
	isCancelled,
} from "@bittery/client-runtime/presentation";
import type { UnsavedChange } from "@bittery/client-runtime/protocol";
import { useRuntimeClient } from "@bittery/client-runtime/react";
import { useI18n } from "@bittery/i18n/react";
import { Button, Chooser } from "@bittery/ui";
import { type ReactNode, useState } from "react";
import { useToast } from "../frame/messages";
import { useVaultKeyTalk } from "../vaults/vault-key-talk";
import { useVaultChoices } from "../vaults/vault-look";
import { useItems } from "./items-provider";

/** The Server has lost it, or only has an older version. Everything of it goes back in one step. */
export const isNewerHere = (change: UnsavedChange) =>
	change.rejectionCode === "server_is_older";

export const itemsIn = (changes: readonly UnsavedChange[]) =>
	changes.reduce((count, { items }) => count + items.length, 0);

/** `isLeft` says that somebody has pressed the button, and some are still there. */
export function useSaveNewer(accountId: string | null, wasLeft = false) {
	const { m } = useI18n();
	const client = useRuntimeClient();
	const toast = useToast();
	const [isBusy, setIsBusy] = useState(false);
	const [isLeft, setIsLeft] = useState(wasLeft);
	// The last one takes the button along, so the request is not tied to it.
	const save = async (vaultId?: string): Promise<boolean> => {
		if (accountId === null) return true;
		setIsBusy(true);
		try {
			const { saved, left } = await client.saveNewerItems({
				accountId,
				vaultId,
			});
			if (saved > 0)
				toast.success(
					saved === 1
						? m.newer_toast_saved()
						: m.newer_toast_saved_plural({ count: saved }),
				);
			setIsLeft(left > 0);
			return left === 0;
		} catch (error) {
			if (!isCancelled(error)) toast.error(errorText(error));
			return true;
		} finally {
			setIsBusy(false);
		}
	};
	return { save, isBusy, isLeft };
}

/**
 * What the Server does not have any more, as a number and one button. There can be hundreds, so each one
 * of them is shown only when somebody asks.
 */
export function NewerItems({
	accountId,
	changes,
	wasLeft,
	children,
}: {
	accountId: string;
	changes: readonly UnsavedChange[];
	/** The button in the notice has been pressed already. */
	wasLeft?: boolean;
	/** The rows, one for each change. */
	children: ReactNode;
}) {
	const { m } = useI18n();
	const ask = useVaultKeyTalk();
	const { save, isBusy, isLeft } = useSaveNewer(accountId, wasLeft);
	const { vaults } = useItems();
	const choices = useVaultChoices(creatableVaults(vaults));
	const [isOpen, setIsOpen] = useState(false);
	const count = itemsIn(changes);

	const locked = vaults.find(
		({ id, unconfirmedKeyId }) =>
			unconfirmedKeyId !== null &&
			changes.some(({ vaultId }) => vaultId === id),
	);
	const waiting = locked && changes.filter((it) => it.vaultId === locked.id);
	return (
		<section
			data-testid="newer-items"
			className="grid gap-3 rounded-in bg-well p-3 text-small shadow-well"
		>
			<div className="flex flex-wrap items-center justify-between gap-3">
				<div className="min-w-0 flex-1 basis-56 text-pretty">
					<p className="font-medium">
						{count === 1 ? m.newer_title() : m.newer_title_plural({ count })}
					</p>
					<p className="text-ink-soft">{m.newer_text()}</p>
				</div>
				<Button
					variant="main"
					busy={isBusy && m.form_saving()}
					onClick={() => void save()}
					data-testid="newer-items-save"
				>
					{count === 1 ? m.newer_save() : m.newer_save_all()}
				</Button>
			</div>
			{isLeft &&
				(locked && waiting ? (
					<Left
						text={
							itemsIn(waiting) === 1
								? m.newer_left_key({ vault: locked.name })
								: m.newer_left_key_plural({
										count: itemsIn(waiting),
										vault: locked.name,
									})
						}
					>
						<Button
							onClick={() =>
								void ask(locked).then((isFine) => {
									if (isFine) void save();
								})
							}
						>
							{m.key_notice_ask()}
						</Button>
					</Left>
				) : (
					<Left
						text={
							count === 1
								? m.newer_left_vault()
								: m.newer_left_vault_plural({ count })
						}
					>
						<Chooser
							title={m.vault_choose()}
							ask={m.vault_find()}
							options={choices}
							value={null}
							onChoose={(vaultId) => void save(vaultId)}
							trigger={
								<Button disabled={isBusy || choices.length === 0}>
									{m.vault_choose()}
								</Button>
							}
						/>
					</Left>
				))}
			<div>
				<Button aria-expanded={isOpen} onClick={() => setIsOpen((now) => !now)}>
					{isOpen ? m.newer_hide() : m.newer_show()}
				</Button>
			</div>
			{isOpen && children}
		</section>
	);
}

/** Why some of them are still here, and what helps. */
function Left({ text, children }: { text: string; children: ReactNode }) {
	return (
		<div
			role="status"
			data-testid="newer-items-left"
			className="flex flex-wrap items-center justify-between gap-3 border-t pt-3"
		>
			<p className="min-w-0 flex-1 basis-56 text-pretty">{text}</p>
			{children}
		</div>
	);
}
