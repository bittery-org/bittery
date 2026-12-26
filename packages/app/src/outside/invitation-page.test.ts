import { expect, test } from "bun:test";
import {
	LOADING_SESSION,
	type RuntimeSessionSnapshot,
} from "@bittery/client-runtime/client";
import { otherAccountEmail } from "./invitation-page";

function session(
	partial: Partial<RuntimeSessionSnapshot>,
): RuntimeSessionSnapshot {
	return { ...LOADING_SESSION, ...partial } as RuntimeSessionSnapshot;
}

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
