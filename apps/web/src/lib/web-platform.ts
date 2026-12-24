import { knockAt, type Platform } from "@bittery/app";
import { getServerUrl } from "./auth-server";
import { openFile } from "./open-file";
import { shareLinkApi } from "./share-link";

/** What the pages need from a browser. */
export const webPlatform: Omit<Platform, "onLogOut"> = {
	serverUrl: getServerUrl(),
	version: import.meta.env.VITE_APP_VERSION,
	publicApi: shareLinkApi,
	knock: () =>
		knockAt(getServerUrl(), (request) =>
			fetch(request, { credentials: "omit", cache: "no-store" }),
		),
	onNewAddress: () => location.assign("/open"),
	opensInDesktopApp: true,
	openFile,
};
