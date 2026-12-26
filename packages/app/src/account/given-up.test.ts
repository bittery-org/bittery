import { expect, test } from "bun:test";
import type { RuntimeSessionSnapshot } from "@bittery/client-runtime/client";
import { whyGivenUp } from "./given-up";

const why = (
	state: RuntimeSessionSnapshot["state"],
	waitingReason: RuntimeSessionSnapshot["waitingReason"],
) => whyGivenUp({ state, waitingReason });

test("an Account is given up once it is closed, and not while Core still clears it", () => {
	expect(why("signedOut", "removedFromTeam")).toBe("removedFromTeam");
	expect(why("signedOut", "deviceSignedOut")).toBe("deviceSignedOut");
	expect(why("signedOut", "accountDeleted")).toBe("accountDeleted");
	// The sign-in would lead an open Account back to the app, and the app back to the sign-in.
	expect(why("unlocked", "removedFromTeam")).toBeNull();
	expect(why("locked", "deviceSignedOut")).toBeNull();
});

test("a Session that is over only asks for the password", () => {
	expect(why("signedOut", "reauthenticationRequired")).toBeNull();
	expect(why("signedOut", null)).toBeNull();
});
