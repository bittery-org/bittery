import path from "node:path";
import { fileURLToPath } from "node:url";
import { defineConfig } from "@playwright/test";
import { E2E_SERVER_RATE_LIMITS } from "../web/tests/e2e-server-env";
import { E2E_DOOR_KEY } from "../web/tests/fixtures/door";
import {
	E2E_POSTGRES_BASE_URL,
	EMPTY_E2E_DATABASE,
} from "../web/tests/fixtures/e2e-database";

/**
 * The Extension on the Runtime in a real browser, with a real Server and an empty database. The port
 * and the database are also used by the tests of apps/web, so only one of the two runs at a time.
 */

const extension = path.dirname(fileURLToPath(import.meta.url));
const SERVER_URL = "http://localhost:3020";

export default defineConfig({
	testDir: "./tests/browser",
	// Each needs an empty Server. The one with the desktop app also needs what that is built with.
	testMatch: process.env.BITTERY_DESKTOP
		? "desktop.spec.ts"
		: "runtime.spec.ts",
	workers: 1,
	reporter: "list",
	timeout: 90_000,
	expect: { timeout: 10_000 },
	webServer: {
		command: "node ../web/tests/e2e-launch.mjs",
		cwd: extension,
		url: `${SERVER_URL}/healthz`,
		reuseExistingServer: false,
		timeout: 300_000,
		env: {
			...E2E_SERVER_RATE_LIMITS,
			HOST: "127.0.0.1",
			PORT: "3020",
			DATABASE_URL: `${E2E_POSTGRES_BASE_URL}/${EMPTY_E2E_DATABASE}`,
			NODE_ENV: "test",
			BITTERY_ENABLE_DEV_AUTH_STUBS: "false",
			BITTERY_DEV_MAIL_OUTBOX: path.join(
				extension,
				"node_modules/.cache/mail-outbox",
			),
			BITTERY_DOOR_KEY: E2E_DOOR_KEY,
			JWT_SECRET: "e2e-jwt-secret-not-used-outside-tests",
			WEB_APP_URL: SERVER_URL,
			RATE_LIMIT_ADAPTER: "postgres",
			RATE_LIMIT_REDIS_URL: "",
			REDIS_URL: "",
			TRUST_PROXY_MODE: "none",
		},
	},
});
