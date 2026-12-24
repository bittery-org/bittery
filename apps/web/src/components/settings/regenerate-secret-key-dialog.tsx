import { downloadKit } from "@bittery/app";
import { useRuntimeAccountIdentity } from "@bittery/client-runtime/react";
import { toast } from "@bittery/ui";
import { IconArrowLeftRight as RefreshCw } from "@bittery/ui/icons";
import { getServerUrl } from "@/lib/auth-server";
import { useI18n } from "@/providers/i18n-provider";
import { NewKeyDialog } from "./new-key-dialog";

export function RegenerateSecretKeyDialog({
	accountId,
	onChanged,
}: {
	accountId: string;
	onChanged: () => void;
}) {
	const { m } = useI18n();
	const identity = useRuntimeAccountIdentity();

	const downloadNewKit = async (secretKey: string) => {
		await downloadKit({
			keys: { secretKey },
			owner: [identity?.name, identity?.email].filter((name) => name != null),
			serverUrl: getServerUrl(),
		});
		toast.success(m.settings_kit_downloaded());
	};

	return (
		<NewKeyDialog
			accountId={accountId}
			kind="secretKey"
			icon={<RefreshCw className="mr-2 h-4 w-4" />}
			destructive
			downloadKit={downloadNewKit}
			testId="regenerate-secret-key-dialog"
			onChanged={onChanged}
			texts={{
				trigger: m.settings_secret_key_regenerate_trigger(),
				title: m.settings_secret_key_regenerate_title(),
				description: m.settings_secret_key_regenerate_description(),
				warning: m.settings_secret_key_regenerate_warning(),
				passwordLabel: m.settings_secret_key_regenerate_field_password(),
				passwordPlaceholder:
					m.settings_secret_key_regenerate_placeholder_password(),
				generate: m.settings_secret_key_regenerate_action_generate(),
				displayTitle: m.settings_secret_key_regenerate_display_title(),
				displayDescription:
					m.settings_secret_key_regenerate_display_description(),
				displayKeyLabel: m.settings_secret_key_regenerate_display_key_label(),
				displayNotice: (
					<>
						<strong>{m.settings_secret_key_regenerate_important()}</strong>{" "}
						{m.settings_common_recovery_key_ends()}
					</>
				),
				copyLabel: m.settings_secret_key_regenerate_copy_label(),
				acknowledgement:
					m.settings_secret_key_regenerate_display_acknowledgement(),
				confirm: m.settings_secret_key_regenerate_action_confirm(),
				changed: m.settings_secret_key_regenerate_toast_regenerated(),
				refused: m.settings_secret_key_regenerate_toast_regenerate_failed(),
				unknown: m.settings_secret_key_regenerate_unknown(),
			}}
		/>
	);
}
