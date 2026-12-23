import { writeFile } from "node:fs/promises";
import { join } from "node:path";
import type { BrowserContext, Page } from "@playwright/test";
import {
	generateTestUser,
	signIn,
	signUpFromInvite,
	type TestUser,
} from "./auth";
import { createVault } from "./vault";

interface RecipientIdentity {
	userId: string;
	email: string;
	fingerprint: string;
}

interface FixtureAccount {
	accountId: string;
	serverUrl: string;
	email: string;
	masterPassword: string;
}

/** Assigned before prepare: every partially created User retains the same scoped cleanup owner. */
export function nativeReadOnlyVault(
	page: Page,
	directory: string,
	recipient: TestUser,
	captureAccount: (page: Page, user: TestUser) => Promise<FixtureAccount>,
	deleteUser: (page: Page, account: FixtureAccount) => Promise<boolean>,
) {
	const browser = page.context().browser();
	if (!browser) throw new Error("Read-only fixture requires a Browser context");
	const credentials = join(directory, "read-only-vault-owner.json");
	const appOrigin = new URL(page.url()).origin;
	let owner = generateTestUser();
	let context: BrowserContext | undefined;
	let ownerPage: Page | undefined;
	let account: FixtureAccount | undefined;
	let identity: RecipientIdentity | undefined;
	let signupStarted = false;
	const save = (phase: string) =>
		writeFile(
			credentials,
			JSON.stringify({ phase, owner, account, recipient: identity }),
			{ mode: 0o600 },
		);
	const signInOwner = async () => {
		await context?.close();
		context = await browser.newContext({ baseURL: appOrigin });
		ownerPage = await context.newPage();
		await signIn(ownerPage, owner);
		account = await captureAccount(ownerPage, owner);
		await save("account-captured");
	};
	return {
		async prepare() {
			identity = await page.evaluate(async (email) => {
				const path = "/src/lib/runtime.ts";
				const { runtimeClient } = (await import(
					path
				)) as typeof import("../../src/lib/runtime");
				const session = runtimeClient.session().getSnapshot();
				const account = session.accounts.find(
					(entry) => entry.accountId === session.accountId,
				);
				if (account?.displayIdentity?.email !== email)
					throw new Error("Read-only recipient identity is not current");
				return {
					...(await runtimeClient.ownKeyFingerprint({
						accountId: account.accountId,
					})),
					email,
				};
			}, recipient.email);
			await save("before-invitation");
			const token = await page.evaluate(async (email) => {
				const path = "/src/lib/runtime.ts";
				const { runtimeClient } = (await import(
					path
				)) as typeof import("../../src/lib/runtime");
				const accountId = runtimeClient.resolveAccount();
				if (!accountId) throw new Error("The recipient is not signed in");
				const { team } = await runtimeClient.readTeamPage({ accountId });
				if (!team) throw new Error("The recipient has no Team");
				const invitation = await runtimeClient.createTeamInvitation({
					accountId,
					teamId: team.id,
					email,
					role: "admin",
				});
				if (invitation.type !== "teamInvitationCreated")
					throw new Error("The Invitation was not created");
				return invitation.token;
			}, owner.email);
			context = await browser.newContext();
			ownerPage = await context.newPage();
			const member = ownerPage;
			// The credentials are on disk before the User exists. The protected file is retained
			// whenever scoped User cleanup is unproved.
			owner = await signUpFromInvite(
				member,
				new URL(`/invite/${encodeURIComponent(token)}`, page.url()).href,
				owner,
				async (registered) => {
					owner = registered;
					signupStarted = true;
					await save("signup-prepared");
				},
			);
			await save("signup-ready");
			await signInOwner();
			const runtimeOwner = ownerPage;
			if (!runtimeOwner || !account)
				throw new Error("Invited Runtime Account was not installed");
			const vaultId = await createVault(
				runtimeOwner,
				"Native read-only Travel choice",
				{
					type: "team",
				},
			);
			await runtimeOwner.evaluate(
				async ({ accountId, vaultId, recipient }) => {
					const path = "/src/lib/runtime.ts";
					const { runtimeClient } = (await import(
						path
					)) as typeof import("../../src/lib/runtime");
					const members = await runtimeClient.listAvailableVaultMembers({
						accountId,
						vaultId,
					});
					const member = members.find(
						({ userId }) => userId === recipient.userId,
					);
					if (!member) throw new Error("The recipient is not in the Team");
					const { scope } = await runtimeClient.recipientKeyScope({
						accountId,
					});
					await runtimeClient.verifyRecipientKey({
						accountId,
						scope,
						recipientUserId: member.userId,
						publicKey: member.publicKey,
						expectedFingerprint: recipient.fingerprint,
					});
					const added = await runtimeClient.addVaultMember({
						accountId,
						vaultId,
						userId: member.userId,
						role: "read-only",
					});
					if (added.type !== "vaultMemberAdded")
						throw new Error("The recipient did not get the Vault");
				},
				{ accountId: account.accountId, vaultId, recipient: identity },
			);
			await save("read-only-grant-confirmed");
			return vaultId;
		},
		async close() {
			let deleted = !signupStarted;
			try {
				if (signupStarted && ownerPage) {
					await save("cleanup-started");
					if (!account) await signInOwner();
					if (!ownerPage || !account)
						throw new Error("Invited Runtime cleanup Account is unavailable");
					deleted = await deleteUser(ownerPage, account);
					await save(
						deleted ? "user-deletion-proved" : "user-deletion-unproved",
					);
				}
			} catch {
				deleted = false;
			} finally {
				try {
					await context?.close();
				} catch {
					deleted = false;
				}
			}
			return deleted;
		},
	};
}
