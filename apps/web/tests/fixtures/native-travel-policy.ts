import { readFile, writeFile } from "node:fs/promises";
import { join } from "node:path";
import type { Page } from "@playwright/test";
import type { TestUser } from "./auth";
import { coreDevice } from "./core-device";

/** Another Device of the User changes the Travel policy; native Core owns its reaction. */
export async function nativeTravelPolicy(
	page: Page,
	directory: string,
	user: TestUser,
) {
	const request = join(directory, "native-travel-policy-request");
	const acknowledgement = join(
		directory,
		"native-travel-policy-acknowledgement",
	);
	await writeFile(request, "", { mode: 0o600 });
	await writeFile(acknowledgement, "", { mode: 0o600 });
	const browser = page.context().browser();
	if (!browser) throw new Error("The policy fixture needs a Browser");
	const device = await coreDevice(browser, new URL(page.url()).origin, user);
	const { accountId } = device;
	const apply = async (action: string, vaultId: string) => {
		const vaultIds = await device.vaultIds();
		const answer = await device.request(
			action === "enable"
				? {
						type: "enableTravelMode",
						accountId,
						stayingVaultIds: vaultIds.filter((id) => id !== vaultId),
					}
				: {
						type: "disableTravelMode",
						accountId,
						masterPassword: user.password,
					},
		);
		if (answer.type !== "travelMode" || answer.result.type !== "confirmed")
			throw new Error(`The Server did not confirm the policy: ${action}`);
	};
	let stopped = false;
	let previous = "";
	const actions: string[] = [];
	const task = (async () => {
		while (!stopped) {
			const raw = await readFile(request, "utf8");
			if (raw && raw !== previous) {
				const input = JSON.parse(raw) as {
					action: string;
					vaultId: string;
					operationId: string;
				};
				if (
					!["enable", "disable"].includes(input.action) ||
					![input.vaultId, input.operationId].every((id) =>
						/^[0-9a-f-]{36}$/.test(id),
					)
				)
					throw new Error("Invalid native policy fixture request");
				previous = raw;
				try {
					await apply(input.action, input.vaultId);
					console.info(
						"Native policy fixture completed:",
						input.action,
						Date.now(),
					);
					actions.push(input.action);
					await writeFile(
						acknowledgement,
						JSON.stringify({ ...input, ok: true }),
					);
				} catch {
					await writeFile(
						acknowledgement,
						JSON.stringify({ ...input, ok: false }),
					);
					throw new Error(
						`Actual second-device Server policy ${input.action} failed`,
					);
				}
			}
			await new Promise((resolve) => setTimeout(resolve, 25));
		}
	})();
	void task.catch(() => undefined);
	return {
		request,
		acknowledgement,
		actions,
		async close() {
			stopped = true;
			try {
				await task;
			} finally {
				await device.close();
			}
		},
	};
}
