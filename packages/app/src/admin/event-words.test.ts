import { expect, test } from "bun:test";
import type { AuditLogEvent } from "@bittery/client-runtime/protocol";
import { setLocale } from "@bittery/i18n/paraglide/runtime";
import { deviceOf } from "./device-of";
import { eventWord, type KnownNames } from "./event-words";

setLocale("en", { reload: false });

const known: KnownNames = {
	person: (id) => ({ mila: "Mila" })[id],
	vault: (id) => ({ family: "Family" })[id],
	item: (id) => ({ netflix: { title: "Netflix", vaultId: "family" } })[id],
};
const event = (action: string, id: string, details?: object) =>
	({
		action,
		entity: { id, type: null },
		metadataJson: details ? JSON.stringify(details) : null,
		result: "success",
	}) as AuditLogEvent;
const word = (...of: Parameters<typeof event>) =>
	eventWord(event(...of), known);

test("an event names what this Device knows", () => {
	expect(word("vault_member_added", "family", { addedUserId: "mila" })).toBe(
		"Added Mila to “Family”",
	);
	expect(word("item_deleted", "netflix", { vaultId: "family" })).toBe(
		"Moved “Netflix” in “Family” to the trash",
	);
	expect(word("vault_updated", "family", { importedCount: 7 })).toBe(
		"Imported 7 items into “Family”",
	);
});

test("what this Device does not know is told without an id", () => {
	expect(word("vault_deleted", "7f3a", undefined)).not.toContain("7f3a");
	expect(word("item_created", "7f3a", { vaultId: "9c1b" })).toBe(
		"Created an item",
	);
	expect(word("something_new", "7f3a")).toBe("Changed something");
});

test("an Account that the Team locked is named although its User is gone", () => {
	expect(word("team_account_locked", "gone", { name: "Oskar Lindner" })).toBe(
		"Locked the account of Oskar Lindner",
	);
	expect(word("team_account_unlocked", "gone", { name: "Oskar Lindner" })).toBe(
		"Unlocked the account of Oskar Lindner",
	);
});

test("what somebody did to files, links and the Team is told in words", () => {
	expect(word("item_updated", "netflix", { vaultId: "family" })).toBe(
		"Changed “Netflix” in “Family”",
	);
	expect(word("item_file_deleted", "netflix", { vaultId: "family" })).toBe(
		"Deleted a file of “Netflix” in “Family”",
	);
	expect(word("share_links_closed", "share_links")).toBe(
		"Turned share links off for everybody",
	);
	expect(word("team_renamed", "team", { name: "Studio" })).toBe(
		"Renamed the team to “Studio”",
	);
	expect(
		word("team_invitation_cancelled", "1", { email: "ada@example.test" }),
	).toBe("Withdrew the invitation of ada@example.test");
});

test("whoever left the Team is still named", () => {
	const left = { name: "Oskar Lindner", reason: "administrative_removal" };
	expect(word("team_member_removed", "gone", left)).toBe(
		"Removed Oskar Lindner from the team",
	);
	expect(
		word("team_member_removed", "gone", { ...left, reason: "voluntary_leave" }),
	).toBe("Left the team");
});

test("many failed tries are told with their number", () => {
	expect(word("sign_in_failed", "mila", { tries: 1 })).toBe(
		"Could not sign in",
	);
	expect(word("sign_in_failed", "mila", { tries: 30 })).toBe(
		"Could not sign in, 30 times",
	);
	expect(word("recovery_code_failed", "mila", { tries: 4 })).toBe(
		"Failed to recover the account, 4 times",
	);
});

test("an iPhone is no Mac", () => {
	const of = (fullUserAgent: string) =>
		deviceOf({ maskedUserAgent: "Safari", fullUserAgent });
	expect(of("Mozilla/5.0 (iPhone; CPU iPhone OS 19_2 like Mac OS X)")).toBe(
		"Safari on iPhone",
	);
	expect(of("Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7)")).toBe(
		"Safari on macOS",
	);
	expect(deviceOf({ maskedUserAgent: null, fullUserAgent: null })).toBeNull();
});
