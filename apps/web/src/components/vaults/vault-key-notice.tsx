import { isConnectionRequired } from "@bittery/client-runtime/presentation";
import { useRuntimeClient } from "@bittery/client-runtime/react";
import { Button, ConfirmDialog, toast } from "@bittery/ui";
import { IconKey as Key } from "@bittery/ui/icons";
import { useState } from "react";
import { replaceVaultKey } from "@/lib/replace-vault-key";
import { useI18n } from "@/providers/i18n-provider";
import { useRecipientKeyVerification } from "@/providers/recipient-key-verification-provider";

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
			toast.error(
				isConnectionRequired(error)
					? m.server_command_offline()
					: m.vault_key_notice_toast_failed(),
			);
		} finally {
			setIsReplacing(false);
		}
	};

	return (
		<div
			role="status"
			className="flex shrink-0 items-start gap-2.5 border-b px-2.5 py-2"
			data-testid="vault-key-notice"
		>
			<Key className="mt-0.5 size-3.5 shrink-0 text-warning" />
			<div className="min-w-0 flex-1 space-y-1.5">
				<p className="font-medium text-xs">{m.vault_key_notice_title()}</p>
				<p className="text-muted-foreground text-xs">
					{m.vault_key_notice_description()}
				</p>
				<Button
					variant="outline"
					size="sm"
					className="h-7 px-2.5 text-xs"
					onClick={handleReplace}
					disabled={isReplacing}
				>
					{isReplacing
						? m.vault_key_notice_action_replacing()
						: m.vault_key_notice_action_replace()}
				</Button>
				<ConfirmDialog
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
					destructive
					testId="vault-key-unreadable"
				/>
			</div>
		</div>
	);
}

/** The person closed the verification. That needs no error message. */
function isCancelled(error: unknown): boolean {
	return (
		typeof error === "object" &&
		error !== null &&
		"code" in error &&
		error.code === "CANCELLED"
	);
}
