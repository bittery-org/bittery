import {
	type EmergencyKit,
	RuntimeRequestError,
} from "@bittery/client-runtime/client";
import {
	CURRENT_USER_RESOURCE,
	errorText,
	mayHaveBeenApplied,
	serverReadKey,
} from "@bittery/client-runtime/presentation";
import type { CredentialChange } from "@bittery/client-runtime/protocol";
import {
	DEVICE_SESSIONS_RESOURCE,
	useRuntimeClient,
} from "@bittery/client-runtime/react";
import { useI18n } from "@bittery/i18n/react";
import { toast } from "@bittery/ui";
import { useQueryClient } from "@tanstack/react-query";
import { useItems } from "../items/items-provider";

/**
 * What became of a change. `locked`: it is made, but this Device could not open the Account with it, so the
 * app goes to the lock screen. `unknown`: no answer came, and the same change can be sent again to find
 * out.
 */
export type CredentialOutcome =
	| { type: "changed" | "locked" | "unknown" | "wrongPassword" }
	| { type: "refused"; text: string };

export const isWrongPassword = (error: unknown): boolean =>
	error instanceof RuntimeRequestError && error.code === "CREDENTIALS_REJECTED";

/** The same, or the pause after too many wrong ones. Both belong at the field. */
export const isAboutPassword = (error: unknown): boolean =>
	isWrongPassword(error) ||
	(error instanceof RuntimeRequestError && error.code === "RATE_LIMITED");

export function useCredentials() {
	const { m } = useI18n();
	const runtime = useRuntimeClient();
	const queryClient = useQueryClient();
	const { accountId } = useItems();

	/** The Server decides what changes. `refused` is the text for a reason that has no code. */
	const change = async (
		currentMasterPassword: string,
		change: CredentialChange,
		refused: string,
	): Promise<CredentialOutcome> => {
		if (accountId === null) return { type: "locked" };
		try {
			const { unlocked } = await runtime.changeCredentials({
				accountId,
				currentMasterPassword,
				change,
			});
			// The dates and the other devices are only at the Server.
			for (const resource of [CURRENT_USER_RESOURCE, DEVICE_SESSIONS_RESOURCE])
				void queryClient.invalidateQueries({
					queryKey: serverReadKey(resource),
				});
			if (!unlocked) toast.warning(m.credentials_unlock_again());
			return { type: unlocked ? "changed" : "locked" };
		} catch (error) {
			if (mayHaveBeenApplied(error)) return { type: "unknown" };
			if (isWrongPassword(error)) return { type: "wrongPassword" };
			return { type: "refused", text: errorText(error, refused) };
		}
	};

	/** A sheet with a new key of this kind. The key does not count before the change of its kind. */
	const prepareKit = (
		masterPassword: string,
		kind: "recoveryKey" | "secretKey",
	): Promise<EmergencyKit> =>
		runtime.prepareEmergencyKit({
			accountId: accountId ?? "",
			currentMasterPassword: masterPassword,
			kind,
		});

	return { change, prepareKit };
}
