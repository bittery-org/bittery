import type { ChangeCredentialsInput } from "@bittery/client-runtime/client";
import { mayHaveBeenApplied } from "@bittery/client-runtime/presentation";
import { useRuntimeClient } from "@bittery/client-runtime/react";
import { toast } from "@bittery/ui";
import { useQueryClient } from "@tanstack/react-query";
import { useState } from "react";
import { useI18n } from "@/providers/i18n-provider";

interface CredentialChangeTexts {
	changed: string;
	/** The change was certainly not made. */
	failed: string;
	/** Nobody could find out whether it was made, and what to do then. */
	unknown: string;
}

/** Sends one credential change and tells the person what became of it. */
export function useCredentialChange(texts: CredentialChangeTexts) {
	const { m } = useI18n();
	const runtime = useRuntimeClient();
	const queryClient = useQueryClient();
	const [isChanging, setIsChanging] = useState(false);
	/** Stays in the dialog, where a toast would be gone too soon. */
	const [notice, setNotice] = useState<string | null>(null);

	async function change(input: ChangeCredentialsInput) {
		setIsChanging(true);
		setNotice(null);
		try {
			const result = await runtime.changeCredentials(input);
			if (result.type === "currentPasswordRejected") {
				toast.error(m.settings_common_toast_current_password_invalid());
			} else if (result.type === "vaultCreationPending") {
				toast.error(m.settings_common_toast_vault_pending());
			} else {
				if (result.unlocked) toast.success(texts.changed);
				else toast.warning(m.settings_common_toast_changed_unlock_again());
				// Most changes remove the Recovery Key, which Settings reads from the Server.
				void queryClient.invalidateQueries();
			}
			return result.type;
		} catch (error) {
			if (mayHaveBeenApplied(error)) setNotice(texts.unknown);
			else toast.error(texts.failed);
			return "failed";
		} finally {
			setIsChanging(false);
		}
	}

	return { change, isChanging, notice, clearNotice: () => setNotice(null) };
}
