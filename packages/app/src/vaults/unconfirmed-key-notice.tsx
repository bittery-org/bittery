import { errorText, isCancelled } from "@bittery/client-runtime/presentation";
import { useRuntimeClient } from "@bittery/client-runtime/react";
import { useI18n } from "@bittery/i18n/react";
import { Button, Notice, toast } from "@bittery/ui";
import { IconKey as Key } from "@bittery/ui/icons";
import { useState } from "react";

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
		<Notice
			role="status"
			data-testid="unconfirmed-key-notice"
			sign={<Key />}
			title={m.vault_key_unconfirmed_title()}
			action={
				<Button
					variant="main"
					onClick={handleConfirm}
					busy={isConfirming && m.vault_key_unconfirmed_action_confirm()}
				>
					{m.vault_key_unconfirmed_action_confirm()}
				</Button>
			}
		>
			{m.vault_key_unconfirmed_description()}
		</Notice>
	);
}
