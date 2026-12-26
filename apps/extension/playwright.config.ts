import { defineConfig } from "@playwright/test";

/** The Extension on the Runtime in a real browser. Each file starts an empty Server of its own. */

export default defineConfig({
	testDir: "./tests/browser",
	// The one with the desktop app also needs what that is built with.
	testMatch: process.env.BITTERY_DESKTOP ? "desktop.spec.ts" : "*.spec.ts",
	testIgnore: process.env.BITTERY_DESKTOP ? [] : "desktop.spec.ts",
	globalSetup: "./tests/browser/build-once.ts",
	forbidOnly: !!process.env.CI,
	workers: 1,
	reporter: "list",
	timeout: 90_000,
	expect: { timeout: 10_000 },
});
