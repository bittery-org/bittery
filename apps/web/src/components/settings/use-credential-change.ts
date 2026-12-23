import type { ChangeCredentialsInput } from "@bittery/client-runtime/client";
import {
	errorText,
	mayHaveBeenApplied,
} from "@bittery/client-runtime/presentation";
import { useRuntimeClient } from "@bittery/client-runtime/react";
import { toast } from "@bittery/ui";
import { useQueryClient } from "@tanstack/react-query";
import { useState } from "react";
import { useI18n } from "@/providers/i18n-provider";

interface CredentialChangeTexts {
	changed: string;
	/** The Server refused the change for a reason that has no code. */
	refused: string;
	/** Nobody could find out whether it was made, and what to do then. */
	unknown: string;
}

/**
 * Sends one credential change and tells the person what became of it. Answers whether it was made.
 * `onChanged` runs if the Account is open afterwards.
 */
export function useCredentialChange(
	texts: CredentialChangeTexts,
	onChanged?: () => void,
) {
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
			const { unlocked } = await runtime.changeCredentials(input);
			if (unlocked) toast.success(texts.changed);
			else toast.warning(m.settings_common_toast_changed_unlock_again());
			// Most changes remove the Recovery Key, which Settings reads from the Server.
			void queryClient.invalidateQueries();
			if (unlocked) onChanged?.();
			return true;
		} catch (error) {
			if (mayHaveBeenApplied(error)) setNotice(texts.unknown);
			else toast.error(errorText(error, texts.refused));
			return false;
		} finally {
			setIsChanging(false);
		}
	}

	return { change, isChanging, notice, clearNotice: () => setNotice(null) };
}
