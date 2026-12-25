import { errorText, isCancelled } from "@bittery/client-runtime/presentation";
import type { VaultAccess } from "@bittery/client-runtime/protocol";
import {
	useRuntimeClient,
	useRuntimeMutation,
} from "@bittery/client-runtime/react";
import { useI18n } from "@bittery/i18n/react";
import { useQueryClient } from "@tanstack/react-query";
import { useToast } from "../frame/messages";
import { useItems } from "../items/items-provider";
import { TEAM_KEYS } from "./use-team";

export type InvitedRole = "admin" | "member";

interface NewInvitation {
	teamId: string;
	email: string;
	role: InvitedRole;
	/** They wait until the person has joined and somebody gives them. */
	vaults: VaultAccess[];
}

/** Makes an Invitation and answers with its link, or with nothing if there is none. */
export function useInvite() {
	const { m } = useI18n();
	const toast = useToast();
	const runtime = useRuntimeClient();
	const queryClient = useQueryClient();
	const { accountId } = useItems();
	const creation = useRuntimeMutation({
		accountId: () => accountId,
		mutationFn: (input: NewInvitation, signal) =>
			runtime.createTeamInvitation(
				{ accountId: accountId ?? "", ...input },
				{ signal },
			),
	});
	const invite = async (input: NewInvitation): Promise<string | null> => {
		try {
			const created = await creation.mutateAsync(input);
			if (created.type === "teamInvitationCreated") return created.link;
			toast.warning(m.invite_uncertain());
		} catch (error) {
			if (!isCancelled(error))
				toast.error(errorText(error, m.invite_refused()));
		} finally {
			// Also a lost answer may have made one.
			for (const queryKey of TEAM_KEYS)
				void queryClient.invalidateQueries({ queryKey });
		}
		return null;
	};
	return { invite, isSending: creation.isPending };
}
