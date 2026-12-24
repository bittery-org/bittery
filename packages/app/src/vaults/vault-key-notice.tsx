import { errorText, isCancelled } from "@bittery/client-runtime/presentation";
import { useRuntimeClient } from "@bittery/client-runtime/react";
import { useI18n } from "@bittery/i18n/react";
import { Button, Notice, Question, toast } from "@bittery/ui";
import { IconKey as Key } from "@bittery/ui/icons";
import { useState } from "react";
import { replaceVaultKey } from "../runtime/replace-vault-key";
import { useRecipientKeyVerification } from "./recipient-key-verification-provider";

interface VaultKeyNoticeProps {
	vaultId: string;
	members: readonly { userId: string; email: string }[];
}

/** Tells an owner or admin that somebody lost access and that the Vault needs a new key. */
export function VaultKeyNotice({ vaultId, members }: VaultKeyNoticeProps) {
	const client = useRuntimeClient();
	const verification = useRecipientKeyVerification();
	const [isReplacing, setIsReplacing] = useState(false);
	const [unreadable, setUnreadable] = useState<{
		count: number;
		answer: (leave: boolean) => void;
	} | null>(null);
	const { m } = useI18n();

	// The notice disappears as soon as the Vault has its new key, before the answer arrives. The
	// request is not tied to it, or the person would never learn that it worked.
	const handleReplace = async () => {
		setIsReplacing(true);
		try {
			const replaced = await replaceVaultKey(
				client,
				verification,
				vaultId,
				(userId) => members.find((member) => member.userId === userId)?.email,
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
			toast.error(errorText(error, m.vault_key_notice_toast_failed()));
		} finally {
			setIsReplacing(false);
		}
	};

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
