import { isConnectionRequired } from "@bittery/client-runtime/presentation";
import { useRuntimeClient } from "@bittery/client-runtime/react";
import { Button, toast } from "@bittery/ui";
import { IconKey as Key } from "@bittery/ui/icons";
import { useEffect, useRef, useState } from "react";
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
	const active = useRef<AbortController | null>(null);
	const [isReplacing, setIsReplacing] = useState(false);
	const { m } = useI18n();

	useEffect(() => () => active.current?.abort(), []);

	const handleReplace = async () => {
		const controller = new AbortController();
		active.current = controller;
		setIsReplacing(true);
		try {
			await replaceVaultKey(
				client,
				verification,
				vaultId,
				(userId) => members.find((member) => member.userId === userId)?.email,
				controller.signal,
			);
			toast.success(m.vault_key_notice_toast_replaced());
		} catch (error) {
			if (controller.signal.aborted || isCancelled(error)) return;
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
