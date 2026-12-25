import type { RuntimeClient } from "@bittery/client-runtime/client";
import {
	useRuntimeClient,
	useRuntimeSession,
} from "@bittery/client-runtime/react";
import { toast } from "@bittery/ui";
import { useMemo } from "react";

type Client = Pick<RuntimeClient, "session">;
type Say = typeof toast.success;

/** Ends the look after a message that is still there. */
const watched = new Map<string | number, () => void>();

/**
 * Messages about these Accounts. They are only there as long as all of them are open and one of them is on
 * the page. What comes later says nothing any more, because it may name an Item to a stranger.
 */
export function messagesAbout(runtime: Client, accountIds: readonly string[]) {
	const session = runtime.session();
	const isHere = () => {
		const { state, accountId, accounts } = session.getSnapshot();
		return (
			state === "unlocked" &&
			accountIds.some((id) => id === accountId) &&
			accountIds.every((id) =>
				accounts.some(
					(account) =>
						account.accountId === id && account.access === "unlocked",
				),
			)
		);
	};
	const only =
		(say: Say): Say =>
		(text, options) => {
			if (!isHere()) return options?.id ?? "";
			const id = say(text, { ...options, onGone: () => forget(id) });
			forget(id);
			const stop = session.subscribe(() => {
				if (isHere()) return;
				forget(id);
				toast.dismiss(id);
			});
			watched.set(id, stop);
			return id;
		};
	return Object.assign(only(toast), {
		success: only(toast.success),
		error: only(toast.error),
		warning: only(toast.warning),
		loading: only(toast.loading),
	});
}

function forget(id: string | number) {
	watched.get(id)?.();
	watched.delete(id);
}

export type Messages = ReturnType<typeof messagesAbout>;

/** `toast` for everything behind the unlock page. It says something about the Account that is open now. */
export function useToast() {
	const runtime = useRuntimeClient();
	const { accountId } = useRuntimeSession();
	return useMemo(
		() => messagesAbout(runtime, accountId === null ? [] : [accountId]),
		[runtime, accountId],
	);
}
