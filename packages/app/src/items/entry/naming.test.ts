import { expect, test } from "bun:test";
import { frequentAddresses, isWebsite, Naming } from "./naming";

const naming = new Naming([
	{ title: "Google Ads", url: "https://ads.google.com" },
	{ title: "Töpferei", url: "https://www.tonwerk.example/login" },
]);

test("a name leads to its website and a website to its name", () => {
	expect(naming.websiteFor("Netflix")).toBe("netflix.com");
	expect(naming.websiteFor("My netflix account")).toBe("netflix.com");
	expect(naming.websiteFor("Netflixen")).toBe("");
	expect(naming.websiteFor("töpferei")).toBe("tonwerk.example");
	expect(naming.websiteFor("Google Ads")).toBe("ads.google.com");
	expect(naming.websiteFor("Google")).toBe("google.com");
	expect(naming.nameFor("https://www.netflix.com/browse")).toBe("Netflix");
	expect(naming.nameFor("account.proton.me")).toBe("Proton");
	expect(naming.nameFor("garden.example")).toBe("Garden");
	expect(naming.nameFor("garden")).toBe("");
});

test("an address is only complete with its ending", () => {
	expect(isWebsite("netflix.c")).toBe(false);
	expect(isWebsite("netflix.com")).toBe(true);
	expect(isWebsite("192.168.0.1")).toBe(false);
	expect(isWebsite("Dr. House")).toBe(false);
});

test("the addresses used in this Vault come first", () => {
	const login = (username: string, vaultId: string) => ({
		category: "login",
		username,
		vaultId,
	});
	const items = [
		login("me@home.example", "private"),
		login("me@home.example", "private"),
		login("shop@work.example", "work"),
		login("lena", "work"),
	];
	expect(frequentAddresses(items, "work")).toEqual([
		"shop@work.example",
		"me@home.example",
	]);
	expect(frequentAddresses(items, "private")[0]).toBe("me@home.example");
});
