import type { ApiClient } from "@bittery/api-contract";
import { createContext, useContext } from "react";

/** The Server that somebody signs in to, before there is an Account that names one. */
export interface AccountServer {
	/** An app has the whole address here, with its secret part, so a page shows only the host. */
	url: string;
	/** What stands on a kit, so that it always leads back in. A browser has to ask the Server for it. */
	wholeAddress: () => Promise<string>;
	/** The Server did not let the page in. */
	onClosed: () => void;
	/** Asks it something that needs no Account. */
	api: ApiClient;
	/** The person has allowed plain HTTP to another computer. */
	insecureTransportConfirmed: boolean;
	/** Back to the question for the address, if there was one. It was a step of its own then. */
	askAgain?: () => void;
}

export const AccountServerContext = createContext<AccountServer | null>(null);

export function useAccountServer(): AccountServer {
	const server = useContext(AccountServerContext);
	if (!server)
		throw new Error("A page before the app needs an AccountServerProvider.");
	return server;
}
