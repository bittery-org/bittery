import type { Page } from "@playwright/test";
import type { TestUser } from "./auth";

export async function captureFixtureAccount(page: Page, user: TestUser) {
	return page.evaluate(async ({ email, password }) => {
		const runtimePath = "/src/lib/runtime.ts";
		const serverPath = "/src/lib/auth-server.ts";
		const { runtimeClient } = (await import(
			runtimePath
		)) as typeof import("../../src/lib/runtime");
		const { getServerUrl } = (await import(
			serverPath
		)) as typeof import("../../src/lib/auth-server");
		const session = runtimeClient.session().getSnapshot();
		const account = session.accounts.find(
			(account) => account.accountId === session.accountId,
		);
		if (
			!account?.displayIdentity ||
			account.displayIdentity.email !== email ||
			account.displayIdentity.serverUrl !== getServerUrl()
		)
			throw new Error("Fresh fixture Account identity was not published");
		return {
			accountId: account.accountId,
			serverUrl: account.displayIdentity.serverUrl,
			email,
			masterPassword: password,
		};
	}, user);
}

export async function deleteFixtureUser(
	page: Page,
	account: Awaited<ReturnType<typeof captureFixtureAccount>>,
) {
	const response = page.waitForResponse(
		(response) => {
			const request = response.request();
			const url = new URL(response.url());
			return (
				request.method() === "DELETE" &&
				url.origin === new URL(account.serverUrl).origin &&
				url.pathname === "/api/v1/users/me"
			);
		},
		{ timeout: 30_000 },
	);
	const deletion = page.evaluate(async (account) => {
		const path = "/src/lib/runtime.ts";
		const { runtimeClient } = (await import(
			path
		)) as typeof import("../../src/lib/runtime");
		const current = runtimeClient
			.session()
			.getSnapshot()
			.accounts.find((entry) => entry.accountId === account.accountId);
		if (
			current?.displayIdentity?.email !== account.email ||
			current.displayIdentity.serverUrl !== account.serverUrl
		)
			return false;
		try {
			const outcome = await runtimeClient.deleteAccount({
				accountId: account.accountId,
				masterPassword: account.masterPassword,
				confirmEmail: account.email,
			});
			return outcome.type === "deleted";
		} catch {
			return false;
		}
	}, account);
	const [http, result] = await Promise.allSettled([response, deletion]);
	return (
		http.status === "fulfilled" &&
		http.value.status() === 200 &&
		result.status === "fulfilled" &&
		result.value
	);
}
