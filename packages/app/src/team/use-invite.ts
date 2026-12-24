import { errorText } from "@bittery/client-runtime/presentation";
import { useRuntimeClient } from "@bittery/client-runtime/react";
import { useI18n } from "@bittery/i18n/react";
import { toast } from "@bittery/ui";
import { useQueryClient } from "@tanstack/react-query";
import { useEffect, useRef, useState } from "react";
import { useRecipientKeyVerification } from "../vaults/recipient-key-verification-provider";
import { TEAM_KEYS } from "./use-team";

export type InvitedRole = "admin" | "member";

/** The token of a new Invitation, and whether the Vaults could not go along. */
export interface Invited {
	token: string;
	isWithoutVaults: boolean;
}

/**
 * Makes an Invitation. Whoever has an Account already gets the Vaults with it, and for that Core has to
 * know their key. This second half goes with ticket 143.
 */
export function useInvite() {
	const { m } = useI18n();
	const runtime = useRuntimeClient();
	const queryClient = useQueryClient();
	const verification = useRecipientKeyVerification();
	const [isSending, setIsSending] = useState(false);
	const running = useRef<AbortController | null>(null);
	useEffect(() => () => running.current?.abort(), []);

	const send = (
		input: { teamId: string; email: string; role: InvitedRole },
		cancel: AbortSignal,
	): Promise<Invited | null> => {
		let made: string | undefined;
		let isGivingVaults = false;
		return verification
			.run(async (gesture): Promise<Invited | null> => {
				const { accountId, signal } = gesture;
				const created = await runtime.createTeamInvitation(
					{ accountId, ...input },
					{ signal },
				);
				if (created.type === "teamInvitationUncertain") return null;
				made = created.token;
				const { candidate, continuationId } = created;
				if (!candidate) return { token: made, isWithoutVaults: false };
				if (!continuationId) return null;
				try {
					await gesture.checkActive();
					await gesture.approvedKey({ ...candidate, label: input.email });
					await gesture.checkActive();
					isGivingVaults = true;
					const given = await runtime.provisionTeamInvitation(
						{ accountId, continuationId },
						{ signal },
					);
					if (given.type === "teamInvitationUncertain") return null;
					const token =
						given.type === "teamInvitationProvisioned" ? given.token : made;
					return { token, isWithoutVaults: false };
				} finally {
					await runtime
						.releaseInvitationContinuation({ accountId, continuationId })
						.catch(() => undefined);
				}
			}, cancel)
			.catch((error: unknown) => {
				if (made === undefined || cancel.aborted) throw error;
				// The Invitation is there. Without a checked key it gives no Vaults, and its link works.
				return isGivingVaults ? null : { token: made, isWithoutVaults: true };
			});
	};

	const invite = async (input: {
		teamId: string;
		email: string;
		role: InvitedRole;
	}): Promise<Invited | null> => {
		const controller = new AbortController();
		running.current = controller;
		setIsSending(true);
		try {
			const invited = await send(input, controller.signal);
			if (!invited) toast.warning(m.invite_uncertain());
			return invited;
		} catch (error) {
			if (!controller.signal.aborted)
				toast.error(errorText(error, m.invite_refused()));
			return null;
		} finally {
			setIsSending(false);
			// Also a lost answer may have made one.
			for (const queryKey of TEAM_KEYS)
				void queryClient.invalidateQueries({ queryKey });
		}
	};
	return { invite, isSending };
}
