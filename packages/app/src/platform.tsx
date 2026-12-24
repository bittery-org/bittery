import type { ApiClient } from "@bittery/api-contract";
import type { WebClientRuntime } from "@bittery/client-runtime/web";
import { createContext, type ReactNode, useContext } from "react";

/** What an app has to bring along, because Web and Desktop do it differently. */
export interface Platform {
	/** The Server the Account belongs to. Pictures of websites come from there. */
	serverUrl: string;
	/** Asks the Server something that needs no Account. */
	publicApi: () => ApiClient;
	/** Single-use grants for the plaintext of one upload or download. */
	attachments: Pick<
		WebClientRuntime,
		"attachmentUploadSources" | "attachmentDownloadSinks"
	>;
	/** Shows or saves a file that somebody has just decrypted. */
	openFile: (bytes: Uint8Array, name: string) => void;
	/** Takes the Account off this Device, after asking. */
	onLogOut: () => void;
}

const PlatformContext = createContext<Platform | null>(null);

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
