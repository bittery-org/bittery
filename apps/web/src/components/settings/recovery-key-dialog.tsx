import { downloadKit } from "@bittery/app";
import { useRuntimeAccountIdentity } from "@bittery/client-runtime/react";
import { toast } from "@bittery/ui";
import {
	IconArrowLeftRight as RefreshCw,
	IconShieldCheck as Shield,
} from "@bittery/ui/icons";
import { getServerUrl } from "@/lib/auth-server";
import { useI18n } from "@/providers/i18n-provider";
import { NewKeyDialog } from "./new-key-dialog";

/**
 * Sets up a Recovery Key, or replaces the one the Account has. With `onClose` it opens by itself, as an
 * offer after a change that ended the last Recovery Key.
 */
export function RecoveryKeyDialog({
	accountId,
	replace = false,
	onClose,
}: {
	accountId: string;
	replace?: boolean;
	onClose?: () => void;
}) {
	const { m } = useI18n();
	const identity = useRuntimeAccountIdentity();

	const downloadNewKit = async (recoveryKey: string) => {
		await downloadKit({
			keys: { recoveryKey },
			owner: [identity?.name, identity?.email].filter((name) => name != null),
			serverUrl: getServerUrl(),
		});
		toast.success(m.settings_kit_downloaded());
	};

	const common = {
		passwordLabel: m.settings_recovery_key_common_field_current_password(),
		passwordPlaceholder: m.settings_recovery_key_common_placeholder_password(),
		displayDescription: m.settings_recovery_key_common_display_description(),
		copyLabel: m.settings_recovery_key_common_copy_label(),
		unknown: m.settings_recovery_key_common_unknown(),
	};
	return replace ? (
		<NewKeyDialog
			accountId={accountId}
			kind="recoveryKey"
			icon={<RefreshCw className="mr-2 h-4 w-4" />}
			downloadKit={downloadNewKit}
			testId="regenerate-recovery-key-dialog"
			texts={{
				...common,
				trigger: m.settings_recovery_key_regenerate_trigger(),
				title: m.settings_recovery_key_regenerate_title(),
				description: m.settings_recovery_key_regenerate_description(),
				warning: m.settings_recovery_key_regenerate_warning(),
				generate: m.settings_recovery_key_regenerate_action_generate(),
				displayTitle: m.settings_recovery_key_regenerate_display_title(),
				displayKeyLabel: m.settings_recovery_key_regenerate_display_key_label(),
				acknowledgement:
					m.settings_recovery_key_regenerate_display_acknowledgement(),
				confirm: m.settings_recovery_key_regenerate_action_confirm(),
				changed: m.settings_recovery_key_regenerate_toast_regenerated(),
				refused: m.settings_recovery_key_regenerate_toast_regenerate_failed(),
			}}
		/>
	) : (
		<NewKeyDialog
			accountId={accountId}
			kind="recoveryKey"
			icon={<Shield className="mr-2 h-4 w-4" />}
			downloadKit={downloadNewKit}
			testId="setup-recovery-key-dialog"
			onClose={onClose}
			texts={{
				...common,
				trigger: m.settings_recovery_key_setup_trigger(),
				title: m.settings_recovery_key_setup_title(),
				description: onClose
					? m.settings_recovery_key_offer_description()
					: m.settings_recovery_key_setup_description(),
				later: onClose && m.settings_recovery_key_offer_later(),
				generate: m.settings_recovery_key_setup_action_generate(),
				displayTitle: m.settings_recovery_key_setup_display_title(),
				displayKeyLabel: m.settings_recovery_key_setup_display_key_label(),
				acknowledgement:
					m.settings_recovery_key_setup_display_acknowledgement(),
				confirm: m.settings_recovery_key_setup_action_confirm(),
				changed: m.settings_recovery_key_setup_toast_configured(),
				refused: m.settings_recovery_key_setup_toast_configure_failed(),
			}}
		/>
	);
}
