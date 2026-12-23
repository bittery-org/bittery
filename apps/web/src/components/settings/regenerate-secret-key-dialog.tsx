import { toast } from "@bittery/ui";
import { IconArrowLeftRight as RefreshCw } from "@bittery/ui/icons";
import { downloadRecoveryKit } from "@/lib/recovery-kit";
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

	const downloadKit = async (secretKey: string) => {
		const result = await downloadRecoveryKit({
			fileName: "bittery-new-secret-key",
			title: m.settings_secret_key_regenerate_kit_title(),
			subtitle: m.settings_secret_key_regenerate_kit_subtitle(),
			entries: [
				{
					label: m.settings_secret_key_regenerate_kit_entry_label(),
					value: secretKey,
					description: m.settings_secret_key_regenerate_kit_entry_description(),
				},
			],
			cautions: [
				m.settings_secret_key_regenerate_kit_caution_destroy_old(),
				m.settings_secret_key_regenerate_kit_caution_store_offline(),
				m.settings_secret_key_regenerate_kit_caution_setup_recovery_key(),
			],
			footerNote: m.settings_recovery_key_common_kit_footer_note(),
			includeHandwrittenPasswordSection: true,
			labels: {
				documentTitle: m.settings_recovery_key_common_kit_document_title(),
				generatedLabel: m.settings_recovery_key_common_kit_generated_label(),
				storeOfflineHeading:
					m.settings_recovery_key_common_kit_store_offline_heading(),
				badgeText: m.settings_recovery_key_common_kit_badge_text(),
				handwrittenTitle:
					m.settings_secret_key_regenerate_kit_handwritten_title(),
				handwrittenDescription:
					m.settings_secret_key_regenerate_kit_handwritten_description(),
				handwrittenPasswordLabel:
					m.settings_secret_key_regenerate_kit_handwritten_password_label(),
			},
		});
		toast.success(
			result === "pdf-downloaded"
				? m.settings_secret_key_regenerate_toast_kit_pdf_downloaded()
				: m.settings_secret_key_regenerate_toast_kit_text_downloaded(),
		);
	};

	return (
		<NewKeyDialog
			accountId={accountId}
			kind="secretKey"
			icon={<RefreshCw className="mr-2 h-4 w-4" />}
			destructive
			downloadKit={downloadKit}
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
