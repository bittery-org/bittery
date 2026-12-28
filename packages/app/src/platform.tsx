import type { ApiClient } from "@bittery/api-contract";
import { createContext, type ReactNode, useContext } from "react";
import { isLocalServer } from "./local-server";

/** What a stranger gets: the answer of the lock, an ordinary one, or something else. */
export type Knocked = "closed" | "open" | "unclear";

/** What an app has to bring along, because Web and Desktop do it differently. */
export interface Platform {
	/** The Server the Account belongs to. Pictures of websites come from there. */
	serverUrl: string;
	usesDesktopServer?: boolean;
	/** The release that is running, if it is one. */
	version?: string;
	/** Where somebody gets a newer app, if this one does not stay new by itself. */
	releasesUrl?: string;
	/** Asks the Server something that needs no Account. */
	publicApi: () => ApiClient;
	/** Behind the address of a picture that comes from the Server, where no cookie opens it. */
	pictureKey?: string;
	/** Desktop loads Server pictures through the same transport as the Account. */
	serverPicture?: (address: string) => string;
	/** Asks the Server like a stranger, without the secret part of its address. For the administration. */
	knock?: () => Promise<Knocked>;
	/** Leads to where somebody enters the whole address, because the Server has a new one. */
	onNewAddress?: () => void;
	/** Add an address that must still match the original pairing key. */
	onRepairAddress?: () => void;
	/** The app is not this one, so a link can open the address there. */
	opensInDesktopApp?: boolean;
	/** Shows or saves a file that somebody has just decrypted. */
	openFile: (bytes: Uint8Array<ArrayBuffer>, name: string) => Promise<void>;
	/** Leads to the sign-in for one more Account, if this app keeps several. */
	onAddAccount?: () => void;
	/** Takes the Account off this Device, after asking. */
	onLogOut: () => void;
}

const PlatformContext = createContext<Platform | null>(null);

/** The address distinguishes this computer. The Server tells us about paired Devices. */
export function useDesktopServer() {
	const platform = useContext(PlatformContext);
	return (
		!!platform &&
		(platform.usesDesktopServer === true || isLocalServer(platform.serverUrl))
	);
}

export function useServerPicture(address?: string | null) {
	const platform = useContext(PlatformContext);
	if (!platform?.serverPicture || !address) return address;
	const { serverUrl, serverPicture } = platform;
	return address.startsWith(`${serverUrl}/cdn/`) ||
		address.startsWith(`${serverUrl}/favicon/`)
		? serverPicture(address)
		: address;
}

export function PlatformProvider({
	platform,
	children,
}: {
	platform: Platform;
	children: ReactNode;
}) {
	return (
		<PlatformContext.Provider value={platform}>
			{children}
		</PlatformContext.Provider>
	);
}

export function usePlatform(): Platform {
	const platform = useContext(PlatformContext);
	if (!platform) throw new Error("A page needs a PlatformProvider above it.");
	return platform;
}
