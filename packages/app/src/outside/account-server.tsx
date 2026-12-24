import type { ApiClient } from "@bittery/api-contract";
import { createApiClientForServer } from "@bittery/shared/api-client-factory";
import { isRemoteHttpServer } from "@bittery/shared/server-transport-policy";
import { createContext, type ReactNode, useContext, useState } from "react";
import { ServerStep } from "./server-step";

/** The Server that somebody signs in to, before there is an Account that names one. */
export interface AccountServer {
	url: string;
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

export type ConnectToServer = (
	url: string,
	insecureTransportConfirmed: boolean,
) => Omit<AccountServer, "askAgain">;

/**
 * A web page comes from its Server and knows the address. Desktop does not and asks for it. So does
 * whoever would send a password over plain HTTP: that needs a yes first.
 */
export function AccountServerProvider({
	url,
	platform,
	children,
}: {
	url: string | null;
	platform: "web" | "desktop";
	children: ReactNode;
}) {
	const connect: ConnectToServer = (url, insecureTransportConfirmed) => ({
		url,
		insecureTransportConfirmed,
		api: createApiClientForServer(url, undefined, {
			insecureTransportConfirmed,
			clientPlatform: platform,
		}),
	});
	const [known] = useState(() =>
		url !== null && !isRemoteHttpServer(url) ? connect(url, false) : null,
	);
	const [found, setFound] = useState<Omit<AccountServer, "askAgain"> | null>(
		null,
	);
	const [address, setAddress] = useState(url ?? "");

	const server =
		known ?? (found && { ...found, askAgain: () => setFound(null) });
	if (!server)
		return (
			<ServerStep
				address={address}
				onAddressChange={setAddress}
				connect={connect}
				onFound={setFound}
			/>
		);
	return (
		<AccountServerContext.Provider value={server}>
			{children}
		</AccountServerContext.Provider>
	);
}
