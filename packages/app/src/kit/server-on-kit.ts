/** How the Server stands on the Emergency Kit: on the sheet, in its file and in what Bittery compares. */
export function serverOnKit(serverUrl: string): string {
	const { host, pathname } = new URL(serverUrl);
	return host + pathname.replace(/(\/open)?\/*$/, "");
}

/** The whole address, for the sheet that a person keeps. Whoever types it leaves out the `https://`. */
export const addressOnKit = (serverUrl: string): string =>
	serverUrl.replace(/^https:\/\//, "").replace(/\/$/, "");
