import assert from "node:assert/strict";
import { test } from "node:test";
import { signerOf, signingConfig } from "./signing.mjs";

const MAC = "aarch64-apple-darwin";
const WINDOWS = "x86_64-pc-windows-msvc";
const everything = {
	APPLE_SIGNING_IDENTITY: "Developer ID Application: Lena Example (ABCDE12345)",
	WINDOWS_SIGNING_ENDPOINT: "https://weu.codesigning.azure.net",
	WINDOWS_SIGNING_ACCOUNT: "example",
	WINDOWS_SIGNING_PROFILE: "bittery",
};

test("without a certificate nothing is signed and nothing fails", () => {
	const empty = Object.fromEntries(
		Object.keys(everything).map((name) => [name, ""]),
	);
	for (const env of [{}, empty])
		for (const target of [MAC, WINDOWS]) {
			assert.equal(signerOf(target, env), null);
			assert.deepEqual(signingConfig(target, env), {});
		}
	assert.equal(signerOf("x86_64-unknown-linux-gnu", everything), null);
});

test("each system signs with its own certificate", () => {
	const mac = signerOf(MAC, everything);
	assert.equal(mac[0], "codesign");
	assert.ok(mac.includes("runtime"), "Apple asks for the hardened runtime");
	assert.equal(mac.at(-1), everything.APPLE_SIGNING_IDENTITY);
	assert.deepEqual(signingConfig(MAC, everything), {});

	const { cmd, args } = signingConfig(WINDOWS, everything).bundle.windows
		.signCommand;
	assert.deepEqual([cmd, ...args.slice(0, -1)], signerOf(WINDOWS, everything));
	assert.equal(args.at(-1), "%1");
});
