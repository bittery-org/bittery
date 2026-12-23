import type { RuntimeSignupKit } from "@bittery/client-runtime/client";
import {
	downloadRecoveryKit,
	type RecoveryKitDownloadResult,
} from "./recovery-kit";

/** The Emergency Kit of a new Account. */
export function downloadSignupKit({
	secretKey,
	recoveryKey,
}: RuntimeSignupKit): Promise<RecoveryKitDownloadResult> {
	return downloadRecoveryKit({
		fileName: "bittery-emergency-kit",
		title: "Bittery Emergency Kit",
		subtitle: "Contains your Secret Key and Recovery Key for offline storage.",
		entries: [
			{
				label: "Secret Key",
				value: secretKey,
				description:
					"Required with your master password to unlock your account.",
			},
			{
				label: "Recovery Key",
				value: recoveryKey,
				description: "Required to reset your password if forgotten.",
			},
		],
		cautions: [
			"Store this kit offline in a secure location you trust.",
			"Do not save this file in shared folders or chats.",
			"If Secret Key, Recovery Key, and password are all lost, your vault cannot be recovered.",
		],
		footerNote:
			"Bittery is zero-knowledge: recovery material is generated and handled locally in your browser.",
		includeHandwrittenPasswordSection: true,
	});
}
