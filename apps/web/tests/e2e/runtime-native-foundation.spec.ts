import { execFile } from "node:child_process";
import { mkdtemp, readFile, rm, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { promisify } from "node:util";
import type { Page } from "@playwright/test";
import { expect, generateTestUser, signUp, test } from "../fixtures/auth";
import { nativeNetwork } from "../fixtures/native-network";
import { nativeTravelPolicy } from "../fixtures/native-travel-policy";
import {
	captureFixtureAccount,
	deleteFixtureUser,
} from "../fixtures/runtime-account-cleanup";
import { createItem, createVault } from "../fixtures/vault";

const execute = promisify(execFile);
const repository = resolve(import.meta.dirname, "../../../..");

// Web supplies only the existing real signup fixture and isolated Server stack. The assertions
// execute Desktop's linked native Core and OS keychain. This is not Tauri UI acceptance and is
// opt-in because ordinary Web CI must not require Desktop's native SDK and OS credential store.
test("native Runtime signs in and restores its SQLite Replica after process restart", async ({
	page,
}) => {
	await nativeFoundationAcceptance(page, false);
});

test("native Runtime consumes incoming Travel policy while retaining an accepted Vault edit", async ({
	page,
}) => {
	await nativeFoundationAcceptance(page, true);
});

async function nativeFoundationAcceptance(page: Page, incomingTravel: boolean) {
	test.skip(
		process.env.BITTERY_NATIVE_FOUNDATION !== "1",
		"Requires the native Desktop toolchain and a usable real OS keychain",
	);
	test.setTimeout(480_000);
	const user = await signUp(page, generateTestUser());
	const fixtureAccount = await captureFixtureAccount(page, user);
	const directory = await mkdtemp(join(tmpdir(), "bittery-native-foundation-"));
	const credentials = join(directory, "credentials.json");
	await writeFile(
		credentials,
		JSON.stringify({
			serverUrl: fixtureAccount.serverUrl,
			email: user.email,
			password: user.password,
			secretKey: user.secretKey,
		}),
		{ mode: 0o600 },
	);
	const network = await nativeNetwork(directory);
	let policy: Awaited<ReturnType<typeof nativeTravelPolicy>> | undefined;
	let accepted = false;
	let cleanupFailed = false;
	try {
		const expectedItemTitle = `Native foundation ${Date.now()}`;
		const expectedVaultId = await createVault(page, "Native foundation");
		await createItem(page, "login", async (sheet) => {
			await sheet.locator("#title").fill(expectedItemTitle);
			await sheet.locator("#username").fill("native-fixture");
			await sheet.locator("#password").fill("Native-fixture-password-1!");
		});

		const targetVaultId = await createVault(page, "Native Move target");
		if (incomingTravel)
			policy = await nativeTravelPolicy(page, directory, user);
		await writeFile(
			credentials,
			JSON.stringify({
				serverUrl: network.serverUrl,
				networkControl: network.control,
				networkAcknowledgement: network.acknowledgement,
				networkBlockedMove: network.blockedMove,
				networkDeletionTarget: network.deletionTarget,
				networkDeletionReply: network.deletionReply,
				incomingTravel,
				policyRequest: policy?.request ?? "",
				policyAcknowledgement: policy?.acknowledgement ?? "",
				targetVaultId,
				email: user.email,
				password: user.password,
				secretKey: user.secretKey,
				expectedItemTitle,
				expectedVaultId,
			}),
			{ mode: 0o600 },
		);
		const { stdout, stderr } = await execute(
			"cargo",
			[
				"test",
				"--manifest-path",
				"apps/desktop/src-tauri/Cargo.toml",
				"--lib",
				"runtime_host::native::tests::real_server_sign_in_and_authenticated_reopen",
				"--",
				"--ignored",
				"--exact",
				"--nocapture",
			],
			{
				cwd: repository,
				env: {
					...process.env,
					BITTERY_NATIVE_ACCEPTANCE_CREDENTIALS: credentials,
				},
				timeout: 360_000,
			},
		);
		// Cargo exits successfully for an unmatched filter too; acceptance must execute the test.
		expect(stdout).toContain("1 passed; 0 failed");
		expect(stdout).toContain(
			"runtime_host::native::tests::real_server_sign_in_and_authenticated_reopen ... ok",
		);
		const deletionEvidence =
			"Actual native lost DeleteVault reply reconciled after process restart; five exact accepted Item categories rejected by deleted Vault authority";
		expect(stderr).toContain(deletionEvidence);
		expect(stderr).toContain("Real native process restart acceptance passed");
		console.info(deletionEvidence);
		const editEvidence =
			"Actual native Vault edit accepted offline kept its request through a restart and reached current Vault authority";
		expect(stderr).toContain(editEvidence);
		console.info(editEvidence);
		const hiddenEvidence =
			"Actual native incoming hidden Vault policy erased authority, refused a new edit and kept the accepted edit until the Vault was visible again";
		if (incomingTravel) {
			expect(stderr).toContain(hiddenEvidence);
			console.info(hiddenEvidence);
			expect(policy?.actions).toEqual(["enable", "disable"]);
		}
		expect(network.refused).toBeGreaterThan(0);
		expect(network.blockedMoves).toBeGreaterThan(0);
		expect(network.lostDeletions).toBe(1);
		const lost = JSON.parse(await readFile(network.deletionReply, "utf8"));
		expect(lost.kind).toBe("delete_vault");
		expect(lost.result.status).toBe("applied");
		expect(network.deletionRequests.length).toBeGreaterThanOrEqual(2);
		for (const attempt of network.deletionRequests)
			expect(attempt).toEqual({
				operationId: lost.operationId,
				vaultId: lost.result.vaultId,
				body: "{}",
			});
		accepted = true;
	} finally {
		if (!accepted)
			console.error(
				"Native bounded Sync diagnostics:",
				JSON.stringify(network.syncDiagnostics),
			);
		let userDeletionProven = false;
		try {
			userDeletionProven = await deleteFixtureUser(page, fixtureAccount);
		} catch {
			/* Retain evidence; original acceptance failure stays authoritative. */
		}
		if (userDeletionProven)
			console.info(
				"Native foundation scoped Server User deletion proved through public Runtime and actual HTTP200",
			);
		else
			console.error(
				"Native foundation scoped Server User deletion was not proved",
			);

		const cleanup = await Promise.allSettled([
			network.close(),
			policy?.close(),
		]);
		cleanupFailed =
			!userDeletionProven ||
			cleanup.some((result) => result.status === "rejected");
		if (accepted && !cleanupFailed)
			await rm(directory, { recursive: true, force: true });
		else
			console.error(
				`Native foundation acceptance credentials retained with restricted permissions for scoped cleanup: ${directory}`,
			);
	}
	expect(cleanupFailed, "Native foundation fixture cleanup").toBe(false);
}
