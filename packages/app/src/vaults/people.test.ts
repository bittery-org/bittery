import { expect, test } from "bun:test";
import type { RuntimeVaultOption } from "@bittery/client-runtime/presentation";
import { hostOf, seenBy } from "./people";

type Role = RuntimeVaultOption["members"][number]["role"];

/** The first one is whoever looks at it. */
const vault = (...people: [name: string, role: Role][]) => ({
	members: people.map(([name, role], index) => ({
		userId: name,
		name,
		email: `${name}@test`,
		role,
		isYou: index === 0,
	})),
});
const lena: [string, Role] = ["Lena Brandt", "member"];
const others = (...names: string[]) =>
	names.map((name): [string, Role] => [name, "member"]);

test("a Vault says who sees it, and counts the ones it does not name", () => {
	expect(seenBy(vault(lena))).toBe("Only for you");
	const three = vault(lena, ...others("Jonas Brandt", "Mila"));
	expect(seenBy(three)).toBe("Visible to you, Jonas, and Mila");
	expect(seenBy(three, true)).toBe("For you, Jonas, and Mila");
	const seven = vault(lena, ...others("Jonas", "Mila", "Oskar", "R", "K", "P"));
	expect(seenBy(seven)).toBe("Visible to you, Jonas, Mila, Oskar, and 3 more");
	expect(seenBy(seven, true)).toBe("For you, Jonas, and 5 more");
});

test("a Vault that has just been made is only for whoever made it", () => {
	expect(seenBy(vault())).toBe("Only for you");
});

test("the person to ask about a Vault is its owner, else an admin, and never oneself", () => {
	expect(hostOf(vault(lena, ["Mila", "admin"], ["Jonas", "owner"]))).toBe(
		"Jonas",
	);
	expect(hostOf(vault(["Lena", "owner"], ["Mila", "admin"]))).toBe("Mila");
	expect(hostOf(vault(lena, ["Mila", "member"]))).toBeUndefined();
});
