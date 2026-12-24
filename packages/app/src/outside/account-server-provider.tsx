import type { ApiFetch } from "@bittery/api-contract";
import { createApiClientForServer } from "@bittery/shared/api-client-factory";
import { isRemoteHttpServer } from "@bittery/shared/server-transport-policy";
import { type ReactNode, useState } from "react";
import { type AccountServer, AccountServerContext } from "./account-server";
import { ServerStep } from "./server-step";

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
	isAllowed = false,
	platform,
	fetch,
	children,
}: {
	url: string | null;
	/** An Account on this Device belongs to it, so the person has agreed to plain HTTP before. */
	isAllowed?: boolean;
	platform: "web" | "desktop";
	/** How a host asks a Server that the page itself cannot reach. */
	fetch?: ApiFetch;
	children: ReactNode;
}) {
	const connect: ConnectToServer = (url, insecureTransportConfirmed) => ({
		url,
		insecureTransportConfirmed,
		api: createApiClientForServer(url, undefined, {
			insecureTransportConfirmed,
			clientPlatform: platform,
			fetch,
		}),
	});
	const [known] = useState(() =>
		url !== null && (isAllowed || !isRemoteHttpServer(url))
			? connect(url, isAllowed)
			: null,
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
