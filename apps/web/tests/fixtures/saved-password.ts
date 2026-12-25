import { mkdtempSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import path from "node:path";
import { type BrowserContext, chromium } from "@playwright/test";

interface PasswordsPage {
	chrome: {
		passwordsPrivate: { addPassword: (entry: object) => Promise<void> };
	};
}

/**
 * A Chromium that has saved a password for a website, as somebody has who once pressed "Save". Its profile
 * is thrown away, and its keychain is the one for tests, never the one of the computer.
 */
export async function openWithSavedPassword(
	saved: { origin: string; username: string; password: string },
	options: Parameters<typeof chromium.launchPersistentContext>[1] = {},
): Promise<{ context: BrowserContext; close: () => Promise<void> }> {
	const profile = mkdtempSync(path.join(tmpdir(), "bittery-e2e-profile-"));
	const context = await chromium.launchPersistentContext(profile, {
		// The small Chromium of the other tests has no password manager.
		channel: "chromium",
		...options,
	});
	const page = await context.newPage();
	await page.goto("chrome://password-manager/passwords");
	await page.evaluate(
		({ origin, username, password }) =>
			(
				globalThis as unknown as PasswordsPage
			).chrome.passwordsPrivate.addPassword({
				url: origin,
				username,
				password,
				note: "",
				useAccountStore: false,
			}),
		saved,
	);
	await page.close();
	return {
		context,
		close: async () => {
			await context.close();
			rmSync(profile, { recursive: true, force: true });
		},
	};
}
