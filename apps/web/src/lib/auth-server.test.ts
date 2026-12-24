import { expect, test } from "bun:test";
import { getServerUrl } from "./auth-server";

test("a page asks the Server that it came from, and a prerender asks nobody", () => {
	expect(getServerUrl()).toBe("https://server.invalid");
	const { window } = globalThis;
	Object.assign(globalThis, {
		window: { location: { origin: "https://bittery.example" } },
	});
	try {
		expect(getServerUrl()).toBe("https://bittery.example");
	} finally {
		Object.assign(globalThis, { window });
	}
});
