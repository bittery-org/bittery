import { expect, test } from "bun:test";
import { appNavItems, filterNavItems } from "./nav-config";

const paths = (role: Parameters<typeof filterNavItems>[1]) =>
	filterNavItems(appNavItems, role).map((item) => item.path);

test("everybody sees every page but Admin", () => {
	const everybody = ["/home", "/security", "/vaults", "/team", "/settings"];
	expect(paths("member")).toEqual(everybody as never);
	expect(paths(undefined)).toEqual(everybody as never);
});

test("owners and admins also see Admin", () => {
	expect(paths("owner")).toContain("/admin");
	expect(paths("admin")).toContain("/admin");
});
