import { expect, test } from "bun:test";
import type { AccountStatus } from "../../generated/runtime-protocol/contract";
import type { RuntimeSessionSnapshot } from "../client";
import {
	deriveAccountIdentity,
	deriveActiveAccountDisplayIdentity,
} from "./account-identity";

const identity = {
	email: "a@example.test",
	name: "Test Account",
	teamName: "Runtime Team",
	teamAvatarUrl: null,
	serverUrl: "https://vault.example.test",
	secretKeyHint: "A3-A••••",
};

function account(accountId: string): AccountStatus {
	return {
		accountId,
		access: "unlocked",
		failure: null,
		replicaRevision: "1",
		unlockCapabilities: { password: false, desktop: false, signIn: false },
		displayIdentity: { ...identity, email: `${accountId}@example.test` },
	};
}

function session(
	state: RuntimeSessionSnapshot["state"],
	accountId: string | null,
): RuntimeSessionSnapshot {
	return {
		state,
		accountId,
		accounts: [account("account-a"), account("account-b")],
		waitingReason: null,
		code: null,
	};
}

test("the unlocked active Account's local identity is served", () => {
	expect(deriveAccountIdentity(session("unlocked", "account-b"))).toEqual({
		...identity,
		email: "account-b@example.test",
	});
});

test("no identity is served while no Account is unlocked", () => {
	expect(deriveAccountIdentity(session("locked", "account-a"))).toBeNull();
	expect(deriveAccountIdentity(session("unlocked", null))).toBeNull();
	expect(deriveAccountIdentity(session("unlocked", "account-c"))).toBeNull();
});

test("the active Account's identity is named whatever its access", () => {
	expect(
		deriveActiveAccountDisplayIdentity(session("locked", "account-a")),
	).toEqual({ ...identity, email: "account-a@example.test" });
	expect(
		deriveActiveAccountDisplayIdentity(session("signedOut", "account-b")),
	).toEqual({ ...identity, email: "account-b@example.test" });
	expect(
		deriveActiveAccountDisplayIdentity(session("locked", null)),
	).toBeNull();
	expect(
		deriveActiveAccountDisplayIdentity(session("unlocked", "account-c")),
	).toBeNull();
});
