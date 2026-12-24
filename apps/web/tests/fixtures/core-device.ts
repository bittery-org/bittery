import { resolve } from "node:path";
import type {
	RuntimeRequest,
	RuntimeResponse,
} from "@bittery/client-runtime/protocol";
import type { Browser } from "@playwright/test";
import type { TestUser } from "./auth";

const MODULE = `/@fs${resolve(import.meta.dirname, "core-device.browser.ts")}`;

/**
 * Another Device of the same person: a Core of its own in a fresh browser context. It takes plain
 * requests, so it also does what the Web app has no screen for.
 */
export async function coreDevice(
	browser: Browser,
	origin: string,
	user: TestUser,
) {
	const context = await browser.newContext({ baseURL: origin });
	const page = await context.newPage();
	// This page starts no Runtime itself.
	await page.goto("/share/another-device");
	const request = (request: RuntimeRequest): Promise<RuntimeResponse> =>
		page.evaluate(
			async ({ module, request }) => {
				const device = (await import(
					module
				)) as typeof import("./core-device.browser");
				return device.request(request);
			},
			{ module: MODULE, request },
		);
	const accountId = await page.evaluate(
		async ({ module, user }) => {
			const device = (await import(
				module
			)) as typeof import("./core-device.browser");
			return device.signIn(user);
		},
		{ module: MODULE, user },
	);
	const vaultIds = (): Promise<string[]> =>
		page.evaluate(
			async ({ module, accountId }) => {
				const device = (await import(
					module
				)) as typeof import("./core-device.browser");
				return device.vaultIds(accountId);
			},
			{ module: MODULE, accountId },
		);
	return { accountId, request, vaultIds, close: () => context.close() };
}
