import { errorText, isCancelled } from "@bittery/client-runtime/presentation";
import { useRuntimeClient } from "@bittery/client-runtime/react";
import { Button, toast } from "@bittery/ui";
import { IconKey as Key } from "@bittery/ui/icons";
import { useState } from "react";
import { useI18n } from "@/providers/i18n-provider";

interface UnconfirmedKeyNoticeProps {
	accountId: string;
	vaultId: string;
	keyId: string;
}

/** Asks the person about a new Vault key that Bittery could not check. */
export function UnconfirmedKeyNotice({
	accountId,
	vaultId,
	keyId,
}: UnconfirmedKeyNoticeProps) {
	const client = useRuntimeClient();
	const [isConfirming, setIsConfirming] = useState(false);
	const { m } = useI18n();

	const handleConfirm = async () => {
		setIsConfirming(true);
		try {
			await client.confirmVaultKey({ accountId, vaultId, keyId });
			toast.success(m.vault_key_unconfirmed_toast_confirmed());
		} catch (error) {
			if (!isCancelled(error)) toast.error(errorText(error));
		} finally {
			setIsConfirming(false);
		}
	};

	return (
		<div
			role="status"
			className="flex shrink-0 items-start gap-2.5 border-b px-2.5 py-2"
			data-testid="unconfirmed-key-notice"
		>
			<Key className="mt-0.5 size-3.5 shrink-0 text-warning" />
			<div className="min-w-0 flex-1 space-y-1.5">
				<p className="font-medium text-xs">{m.vault_key_unconfirmed_title()}</p>
				<p className="text-muted-foreground text-xs">
					{m.vault_key_unconfirmed_description()}
				</p>
				<Button
					variant="outline"
					size="sm"
					className="h-7 px-2.5 text-xs"
					onClick={handleConfirm}
					disabled={isConfirming}
				>
					{m.vault_key_unconfirmed_action_confirm()}
				</Button>
			</div>
		</div>
	);
}
