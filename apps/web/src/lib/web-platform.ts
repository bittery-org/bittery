import type { Platform } from "@bittery/app";
import { getServerUrl } from "./auth-server";
import { openFile } from "./open-file";
import { shareLinkApi } from "./share-link";

/** What the pages need from a browser. */
export const webPlatform: Omit<Platform, "onLogOut"> = {
	serverUrl: getServerUrl(),
	version: import.meta.env.VITE_APP_VERSION,
	publicApi: shareLinkApi,
	invitationUrl: (token) => `${location.origin}/invite#${token}`,
	openFile,
};
