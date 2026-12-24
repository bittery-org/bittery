import { isServerClosed } from "@bittery/api-contract";
import {
	type ClosedBecause,
	ClosedServerPage,
	SilentServerPage,
	WaitingPage,
} from "@bittery/app";
import { m } from "@bittery/i18n/paraglide/messages";
import { createFileRoute } from "@tanstack/react-router";
import { useCallback, useEffect, useRef, useState } from "react";
import { getServerUrl } from "@/lib/auth-server";
import { listenForAnotherAddress, secondPart } from "@/lib/door";
import { shareLinkApi } from "@/lib/share-link";

export const Route = createFileRoute("/open")({
	head: () => ({ meta: [{ title: m.closed_meta_title() }] }),
	component: Open,
});

type Shown = "waiting" | "silent" | ClosedBecause;

/** Where somebody goes who got in. A new page, so that nothing here remembers the way it came. */
const goIn = (invitationToken: string | null) =>
	location.replace(invitationToken ? `/invite#${invitationToken}` : "/");

/** Exchanges the secret for the cookie that this browser shows from now on. */
async function tryToOpen(
	secret: string,
	invitationToken: string | null,
): Promise<boolean> {
	try {
		await shareLinkApi().door.open(secret);
	} catch (error) {
		if (isServerClosed(error)) return false;
		throw error;
	}
	goIn(invitationToken);
	return true;
}

/** Takes the whole address. It is also the page that everybody sees who has only the short one. */
function Open() {
	const [shown, setShown] = useState<Shown>("waiting");
	const brought = useRef<ReturnType<typeof secondPart>>(null);

	const open = useCallback(async () => {
		setShown("waiting");
		const { secret, hasSecondPart, invitationToken } = brought.current ?? {};
		try {
			if (secret) {
				const isIn = await tryToOpen(secret, invitationToken ?? null);
				if (!isIn) setShown("refused");
				return;
			}
			// Somebody who was here before needs no secret.
			await shareLinkApi().door.address();
			goIn(null);
		} catch (error) {
			if (!isServerClosed(error)) return setShown("silent");
			setShown(hasSecondPart ? "cutOff" : "missing");
		}
	}, []);

	useEffect(() => {
		const begin = () => {
			brought.current = secondPart() ?? brought.current;
			void open();
		};
		begin();
		return listenForAnotherAddress(begin);
	}, [open]);

	if (shown === "waiting") return <WaitingPage />;
	if (shown === "silent")
		return <SilentServerPage onRetry={() => void open()} isRetrying={false} />;
	return (
		<ClosedServerPage because={shown} url={getServerUrl()} onOpen={tryToOpen} />
	);
}
