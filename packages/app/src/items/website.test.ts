import { expect, test } from "bun:test";
import { getFaviconUrl } from "@bittery/shared/favicon";
import { websiteOf } from "./website";

test("a website whose name begins with http opens and has its picture", () => {
	expect(websiteOf({ url: "httpbin.org/get" })).toEqual({
		name: "httpbin.org",
		href: "https://httpbin.org/get",
	});
	expect(getFaviconUrl("httpbin.org", "https://bittery.example")).toBe(
		"https://bittery.example/favicon/httpbin.org",
	);
});

test("an address with its protocol stays as it is", () => {
	for (const url of ["https://shop.example/a", "HTTP://shop.example"])
		expect(websiteOf({ url })).toEqual({ name: "shop.example", href: url });
});
