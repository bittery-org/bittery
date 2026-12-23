import { expect, test } from "bun:test";
import { reportPasswordSecurity } from "../password-analysis";
import type { PublicDecryptedItem } from "../types";

const STRONG = "vK9#mQ2$xL7@pR4!wZ8n";
const login = (id: string, password: string, ageInDays = 0) =>
	({
		id,
		vaultId: "vault-1",
		title: id,
		category: "login",
		favorite: false,
		password,
		createdAt: new Date().toISOString(),
		updatedAt: new Date(Date.now() - ageInDays * 86_400_000).toISOString(),
	}) as PublicDecryptedItem;
const ids = (issues: { item: { id: string } }[]) =>
	issues.map(({ item }) => item.id);

test("weak, reused and old passwords are named, and Items without one do not count", () => {
	const report = reportPasswordSecurity([
		login("weak", "password"),
		login("first", STRONG),
		login("second", STRONG),
		login("old", `${STRONG}-other`, 400),
		login("empty", ""),
	]);
	expect(report.totalPasswords).toBe(4);
	expect(ids(report.weakPasswords)).toEqual(["weak"]);
	expect(ids(report.reusedPasswords)).toEqual(["first", "second"]);
	expect(ids(report.oldPasswords)).toEqual(["old"]);
	expect(report.recommendations.map(({ key }) => key)).toEqual([
		"weak_passwords",
		"reused_passwords",
		"old_passwords",
	]);
	expect(report.securityScore).toBeLessThan(
		reportPasswordSecurity([login("only", STRONG)]).securityScore,
	);
});

test("nothing to judge is no risk", () => {
	const report = reportPasswordSecurity([]);
	expect(report.securityScore).toBe(100);
	expect(report.recommendations.map(({ key }) => key)).toEqual([
		"add_passwords",
	]);
});
