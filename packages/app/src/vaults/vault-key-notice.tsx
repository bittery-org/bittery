import { RuntimeRequestError } from "@bittery/client-runtime/client";
import {
	errorText,
	isCancelled,
	type RuntimeVaultOption,
} from "@bittery/client-runtime/presentation";
import { useRuntimeClient } from "@bittery/client-runtime/react";
import { useI18n } from "@bittery/i18n/react";
import { Button, Notice, Question } from "@bittery/ui";
import { IconUserPlus, IconKey as Key } from "@bittery/ui/icons";
import { useState } from "react";
import { useToast } from "../frame/messages";
import { replaceVaultKey } from "../runtime/replace-vault-key";
import { peopleWord } from "./people";
import { useStrangers } from "./remembered-here";

/** Tells an owner or admin that somebody lost access and that the Vault needs a new key. */
export function VaultKeyNotice({
	vault,
	onLook,
}: {
	vault: Pick<
		RuntimeVaultOption,
		"accountId" | "id" | "members" | "needsNewKey"
	>;
	/** Shows who is in the Vault. */
	onLook: () => void;
}) {
	const { accountId, id: vaultId } = vault;
	const { strangersIn, rememberKnown } = useStrangers();
	const client = useRuntimeClient();
	const [isReplacing, setIsReplacing] = useState(false);
	const [unreadable, setUnreadable] = useState<{
		count: number;
		answer: (leave: boolean) => void;
	} | null>(null);
	const { m } = useI18n();
	const toast = useToast();

	// The notice disappears as soon as the Vault has its new key, before the answer arrives. The
	// request is not tied to it, or the person would never learn that it worked.
	const handleReplace = async () => {
		setIsReplacing(true);
		try {
			const replaced = await replaceVaultKey(
				client,
				accountId,
				vaultId,
				(count) =>
					new Promise((resolve) => {
						setUnreadable({
							count,
							answer: (leave) => {
								setUnreadable(null);
								resolve(leave);
							},
						});
					}),
			);
			if (replaced) toast.success(m.vault_key_notice_toast_replaced());
		} catch (error) {
			if (isCancelled(error)) return;
			if (haveMembersChanged(error)) {
				rememberKnown([vault]);
				return onLook();
			}
			toast.error(errorText(error, m.vault_key_notice_toast_failed()));
		} finally {
			setIsReplacing(false);
		}
	};

	const strangers = strangersIn(vault);
	if (strangers.length > 0)
		return (
			<Notice
				role="status"
				data-testid="vault-strangers-notice"
				sign={<IconUserPlus />}
				title={m.members_strangers({
					people: peopleWord(strangers.map(({ name }) => name)),
				})}
				action={
					<Button variant="main" onClick={onLook}>
						{m.members_look()}
					</Button>
				}
			>
				{m.members_strangers_first()}
			</Notice>
		);
	return (
		<>
			<Notice
				role="status"
				data-testid="vault-key-notice"
				sign={<Key />}
				title={m.vault_key_notice_title()}
				action={
					<Button
						variant="main"
						onClick={handleReplace}
						busy={isReplacing && m.vault_key_notice_action_replacing()}
					>
						{m.vault_key_notice_action_replace()}
					</Button>
				}
			>
				{m.vault_key_notice_description()}
			</Notice>
			<Question
				open={unreadable !== null}
				onOpenChange={(open) => {
					if (!open) unreadable?.answer(false);
				}}
				title={m.vault_key_unreadable_title()}
				description={
					unreadable?.count === 1
						? m.vault_key_unreadable_description_single()
						: m.vault_key_unreadable_description_plural({
								count: unreadable?.count ?? 0,
							})
				}
				cancelLabel={m.vault_key_unreadable_action_cancel()}
				confirmLabel={m.vault_key_unreadable_action_confirm()}
				onConfirm={() => unreadable?.answer(true)}
				isDangerous
				testId="vault-key-unreadable"
			/>
		</>
	);
}

const haveMembersChanged = (error: unknown) =>
	error instanceof RuntimeRequestError &&
	error.code === "VAULT_MEMBERS_CHANGED";
