import { describe, expect, test } from "bun:test";
import {
	detectOS,
	GITHUB_REPO,
	getPrimaryDownloadForOS,
	isNewerRelease,
	latestDownloadUrl,
	RELEASE_ASSETS,
} from "../releases";

describe("releases", () => {
	test("a release is newer by its numbers, and one without numbers never is", () => {
		expect(isNewerRelease("0.10.0", "0.9.9")).toBe(true);
		expect(isNewerRelease("1.0.0", "0.9.9")).toBe(true);
		expect(isNewerRelease("0.9.9", "0.9.9")).toBe(false);
		expect(isNewerRelease("0.9.8", "0.9.9")).toBe(false);
		expect(isNewerRelease("unknown", "0.9.9")).toBe(false);
	});

	test("latestDownloadUrl builds GitHub latest download path", () => {
		expect(latestDownloadUrl(RELEASE_ASSETS.macos)).toBe(
			`https://github.com/${GITHUB_REPO}/releases/latest/download/Bittery.dmg`,
		);
	});

	test("getPrimaryDownloadForOS returns platform-specific assets", () => {
		expect(getPrimaryDownloadForOS("macos")?.filename).toBe(
			RELEASE_ASSETS.macos,
		);
		expect(getPrimaryDownloadForOS("windows")?.filename).toBe(
			RELEASE_ASSETS.windowsSetup,
		);
		expect(getPrimaryDownloadForOS("linux")?.filename).toBe(
			RELEASE_ASSETS.linuxAppImage,
		);
		expect(getPrimaryDownloadForOS("unknown")).toBeNull();
	});

	test("detectOS returns unknown without navigator", () => {
		expect(detectOS()).toBe("unknown");
	});
});
