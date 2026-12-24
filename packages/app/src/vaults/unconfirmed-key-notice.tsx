import type { RuntimeVaultOption } from "@bittery/client-runtime/presentation";
import { useI18n } from "@bittery/i18n/react";
import { Button, Notice } from "@bittery/ui";
import { IconPasskey } from "@bittery/ui/icons";
import { firstNameOf, hostOf } from "./people";
import { useRefusedKeys } from "./remembered-here";
import { useVaultKeyTalk } from "./vault-key-talk";

/** A Vault has a new key, and Bittery could not check who made it. Until somebody has asked, nothing is saved here. */
export function UnconfirmedKeyNotice({
	vault,
	keyId,
}: {
	vault: RuntimeVaultOption;
	keyId: string;
}) {
	const { m } = useI18n();
	const ask = useVaultKeyTalk();
	const isRefused = useRefusedKeys().isRefused(keyId);
	const host = hostOf(vault);
	const name = host && firstNameOf(host);
	return (
		<Notice
			role="status"
			data-testid="unconfirmed-key-notice"
			sign={<IconPasskey />}
			title={isRefused ? m.key_notice_refused() : m.key_notice_new()}
			action={
				<Button variant="main" onClick={() => void ask(vault)}>
					{isRefused ? m.key_notice_ask_again() : m.key_notice_ask()}
				</Button>
			}
		>
			{isRefused
				? m.key_notice_refused_text()
				: name
					? m.key_notice_new_text({ name })
					: m.key_notice_new_text_somebody()}
		</Notice>
	);
}
