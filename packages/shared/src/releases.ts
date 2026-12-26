export const GITHUB_REPO = "bittery-org/bittery";

export const RELEASES_PAGE_URL = `https://github.com/${GITHUB_REPO}/releases`;

/** Whether the first release is newer. One that is no plain number, like "1.2.3", says nothing. */
export function isNewerRelease(release: string, than: string): boolean {
	const parts = (text: string) =>
		/^v?(\d+)\.(\d+)\.(\d+)$/.exec(text)?.slice(1);
	const [a, b] = [parts(release), parts(than)];
	if (!a || !b) return false;
	const at = a.findIndex((part, index) => part !== b[index]);
	return at >= 0 && Number(a[at]) > Number(b[at]);
}

export const RELEASE_ASSETS = {
	macos: "Bittery.dmg",
	windowsSetup: "Bittery-setup.exe",
	linuxAppImage: "Bittery.AppImage",
	linuxDeb: "Bittery.deb",
	extension: "bittery-extension.zip",
} as const;

export function latestDownloadUrl(filename: string): string {
	return `${RELEASES_PAGE_URL}/latest/download/${encodeURIComponent(filename)}`;
}

export const DESKTOP_DOWNLOADS = {
	macos: {
		filename: RELEASE_ASSETS.macos,
		url: latestDownloadUrl(RELEASE_ASSETS.macos),
	},
	windows: {
		filename: RELEASE_ASSETS.windowsSetup,
		url: latestDownloadUrl(RELEASE_ASSETS.windowsSetup),
	},
	linuxAppImage: {
		filename: RELEASE_ASSETS.linuxAppImage,
		url: latestDownloadUrl(RELEASE_ASSETS.linuxAppImage),
	},
	linuxDeb: {
		filename: RELEASE_ASSETS.linuxDeb,
		url: latestDownloadUrl(RELEASE_ASSETS.linuxDeb),
	},
	extension: {
		filename: RELEASE_ASSETS.extension,
		url: latestDownloadUrl(RELEASE_ASSETS.extension),
	},
} as const;
