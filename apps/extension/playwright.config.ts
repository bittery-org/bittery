import { defineConfig } from "@playwright/test";

/** A real browser, native host and Desktop Runtime. */

export default defineConfig({
	testDir: "./tests/browser",
	globalSetup: "./tests/browser/build-once.ts",
	forbidOnly: !!process.env.CI,
	workers: 1,
	reporter: "list",
	timeout: 90_000,
	expect: { timeout: 10_000 },
});
