import { type Platform, PlatformProvider } from "@bittery/app";
import { type ReactNode, useMemo, useState } from "react";
import { LogOutDialog } from "@/components/log-out-dialog";
import { getServerUrl } from "@/lib/auth-server";
import { openFile } from "@/lib/open-file";
import {
	attachmentDownloadSinks,
	attachmentUploadSources,
} from "@/lib/runtime";
import { shareLinkApi } from "@/lib/share-link";

/** What the pages need from a browser. */
export function WebPlatform({ children }: { children: ReactNode }) {
	const [isLoggingOut, setIsLoggingOut] = useState(false);
	const platform = useMemo(
		(): Platform => ({
			serverUrl: getServerUrl(),
			publicApi: shareLinkApi,
			attachments: { attachmentDownloadSinks, attachmentUploadSources },
			openFile,
			onLogOut: () => setIsLoggingOut(true),
		}),
		[],
	);
	return (
		<PlatformProvider platform={platform}>
			{children}
			<LogOutDialog open={isLoggingOut} onOpenChange={setIsLoggingOut} />
		</PlatformProvider>
	);
}
