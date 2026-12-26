import type { ApiFetch } from "@bittery/api-contract";
import { createApiClientForServer } from "@bittery/shared/api-client-factory";
import {
	readServerAddress,
	wholeAddress,
} from "@bittery/shared/server-address";
import { isRemoteHttpServer } from "@bittery/shared/server-transport-policy";
import { type ReactNode, useMemo, useState } from "react";
import { type AccountServer, AccountServerContext } from "./account-server";
import { ServerStep } from "./server-step";

export type FoundServer = Omit<AccountServer, "askAgain" | "onClosed">;
export type ConnectToServer = (
	/** With its secret part, as far as the person has it. */
	address: string,
	insecureTransportConfirmed: boolean,
) => FoundServer;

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
	closedPage,
	children,
}: {
	url: string | null;
	/** An Account on this Device belongs to it, so the person has agreed to plain HTTP before. */
	isAllowed?: boolean;
	platform: "web" | "desktop";
	/** How a host asks a Server that the page itself cannot reach. */
	fetch?: (address: string, insecureTransportConfirmed: boolean) => ApiFetch;
	/** Stands in the field when the page has to ask. */
	suggestion?: string;
	/** Out of the question for the address, to where somebody came from. */
	onBack?: () => void;
	/** Leads from a Server that is known to the question for another one. */
	onAskAgain?: () => void;
	/** For a web page, which has only the one Server. An app asks for the whole address instead. */
	closedPage?: ReactNode;
	children: ReactNode;
}) {
	const connect: ConnectToServer = (address, insecureTransportConfirmed) => {
		const { url, secret } = readServerAddress(address) ?? {
			url: address,
			secret: null,
		};
		const api = createApiClientForServer(url, undefined, {
			insecureTransportConfirmed,
			clientPlatform: platform,
			fetch: fetch?.(address, insecureTransportConfirmed),
		});
		return {
			url: address,
			insecureTransportConfirmed,
			api,
			// The Server may call itself something else than what the person has opened.
			wholeAddress: async () => {
				if (secret !== null) return address;
				const named = (await api.door.address()).data.address;
				return wholeAddress(url, readServerAddress(named)?.secret ?? null);
			},
		};
	};
	const [isClosed, setIsClosed] = useState(false);
	// biome-ignore lint/correctness/useExhaustiveDependencies: a client lives as long as its Server
	const known = useMemo(
		() =>
			url !== null && (isAllowed || !isRemoteHttpServer(url))
				? { ...connect(url, isAllowed), askAgain: onAskAgain }
				: null,
		[url, isAllowed],
	);
	const [found, setFound] = useState<FoundServer | null>(null);
	const [address, setAddress] = useState(url ?? suggestion);

	const server =
		(found && { ...found, askAgain: () => setFound(null) }) ?? known;
	if (isClosed && closedPage) return closedPage;
	if (!server || isClosed)
		return (
			<ServerStep
				address={address}
				onAddressChange={setAddress}
				connect={connect}
				isClosed={isClosed}
				onFound={(next) => {
					setIsClosed(false);
					setFound(next);
				}}
				onBack={
					onBack &&
					(() => {
						// It was closed for the Account that somebody leaves here.
						setIsClosed(false);
						onBack();
					})
				}
			/>
		);
	return (
		<AccountServerContext.Provider
			value={{ ...server, onClosed: () => setIsClosed(true) }}
		>
			{children}
		</AccountServerContext.Provider>
	);
}
