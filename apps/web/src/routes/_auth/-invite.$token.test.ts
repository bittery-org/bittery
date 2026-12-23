import { expect, test } from "bun:test";
import {
	LOADING_SESSION,
	type RuntimeSessionSnapshot,
} from "@bittery/client-runtime/client";
import {
	invitationAuthView,
	invitationSessionMode,
	otherAccountEmail,
} from "./invite.$token";

function session(
	partial: Partial<RuntimeSessionSnapshot>,
): RuntimeSessionSnapshot {
	return { ...LOADING_SESSION, ...partial } as RuntimeSessionSnapshot;
}

test("an invitation link follows the Runtime Account access state", () => {
	expect(
		invitationSessionMode(
			session({ state: "unlocked", accountId: "account-1" }),
		),
	).toBe("signedIn");
	expect(
		invitationSessionMode(session({ state: "locked", accountId: "account-1" })),
	).toBe("locked");
	expect(invitationSessionMode(session({ state: "signedOut" }))).toBe(
		"signedOut",
	);
	expect(invitationSessionMode(LOADING_SESSION)).toBe("loading");
	expect(invitationSessionMode(session({ state: "unavailable" }))).toBe(
		"signIn",
	);
	expect(invitationSessionMode(session({ state: "missing" }))).toBe("signIn");
});

test("locked Accounts start at sign-in while signed-out visitors can sign up", () => {
	expect(invitationAuthView("locked", null)).toBe("signin");
	expect(invitationAuthView("signedOut", null)).toBe("signup");
	expect(invitationAuthView("locked", "signup")).toBe("signup");
});

test("only an Account with another address is the wrong one for an invitation", () => {
	const used = (state: RuntimeSessionSnapshot["state"], email: string) =>
		session({
			state,
			accountId: "account-1",
			accounts: [
				{ accountId: "account-1", displayIdentity: { email } },
			] as unknown as RuntimeSessionSnapshot["accounts"],
		});
	const invited = "Anna@example.test";

	expect(otherAccountEmail(used("unlocked", "ben@example.test"), invited)).toBe(
		"ben@example.test",
	);
	expect(otherAccountEmail(used("locked", "ben@example.test"), invited)).toBe(
		"ben@example.test",
	);
	expect(
		otherAccountEmail(used("unlocked", "anna@example.test"), invited),
	).toBeNull();
	// Nobody uses a signed-out Account, so its owner can sign in or sign up right away.
	expect(
		otherAccountEmail(used("signedOut", "ben@example.test"), invited),
	).toBeNull();
});
