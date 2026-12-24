import type { ApiFetch } from "@bittery/api-contract";
import { createApiClientForServer } from "@bittery/shared/api-client-factory";
import { isRemoteHttpServer } from "@bittery/shared/server-transport-policy";
import { type ReactNode, useMemo, useState } from "react";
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
	suggestion = "",
	onBack,
	onAskAgain,
	children,
}: {
	url: string | null;
	/** An Account on this Device belongs to it, so the person has agreed to plain HTTP before. */
	isAllowed?: boolean;
	platform: "web" | "desktop";
	/** How a host asks a Server that the page itself cannot reach. */
	fetch?: (insecureTransportConfirmed: boolean) => ApiFetch;
	/** Stands in the field when the page has to ask. */
	suggestion?: string;
	/** Out of the question for the address, to where somebody came from. */
	onBack?: () => void;
	/** Leads from a Server that is known to the question for another one. */
	onAskAgain?: () => void;
	children: ReactNode;
}) {
	const connect: ConnectToServer = (url, insecureTransportConfirmed) => ({
		url,
		insecureTransportConfirmed,
		api: createApiClientForServer(url, undefined, {
			insecureTransportConfirmed,
			clientPlatform: platform,
			fetch: fetch?.(insecureTransportConfirmed),
		}),
	});
	// biome-ignore lint/correctness/useExhaustiveDependencies: a client lives as long as its Server
	const known = useMemo(
		() =>
			url !== null && (isAllowed || !isRemoteHttpServer(url))
				? { ...connect(url, isAllowed), askAgain: onAskAgain }
				: null,
		[url, isAllowed],
	);
	const [found, setFound] = useState<Omit<AccountServer, "askAgain"> | null>(
		null,
	);
	const [address, setAddress] = useState(url ?? suggestion);

	const server =
		(found && { ...found, askAgain: () => setFound(null) }) ?? known;
	if (!server)
		return (
			<ServerStep
				address={address}
				onAddressChange={setAddress}
				connect={connect}
				onFound={setFound}
				onBack={onBack}
			/>
		);
	return (
		<AccountServerContext.Provider value={server}>
			{children}
		</AccountServerContext.Provider>
	);
}
