import { execFileSync } from "node:child_process";
import { existsSync, mkdirSync } from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { defineConfig, devices } from "@playwright/test";
import { shouldBuildE2eServerBinaries } from "./scripts/e2e-server-binaries";
import { E2E_SERVER_RATE_LIMITS } from "./tests/e2e-server-env";
import { E2E_DOOR_KEY, KNOWS_THE_ADDRESS } from "./tests/fixtures/door";
import {
	DEFAULT_E2E_DATABASE,
	E2E_POSTGRES_BASE_URL,
	EMPTY_E2E_DATABASE,
} from "./tests/fixtures/e2e-database";
import { MAIL_OUTBOX_PATH } from "./tests/fixtures/mail-outbox";

/**
 * Playwright E2E configuration for the Bittery web app.
 *
 * The web app on :3011 and its API server on :3010, database `bittery_e2e`. A second API server on
 * :3020 has no Account and sends no mail, database `bittery_e2e_empty`. Only `first-signup.spec.ts` uses it.
 *
 * Nothing here may touch :3000 / :3001 or the `bittery` dev database - the dev
 * stack is expected to be running and must survive a suite run untouched.
 *
 * Prerequisites: `pnpm build:crypto-wasm`, a running Postgres
 * (`pnpm db:start`), and Chromium (`pnpm exec playwright install chromium`).
 */

const configDir = path.dirname(fileURLToPath(import.meta.url));
const repoRoot = path.resolve(configDir, "../..");

// Chromium's shared-memory segments live under TMPDIR, and a RAM-backed /tmp
// fills at two workers - renderers then die with ERR_INSUFFICIENT_RESOURCES.
const browserTmpDir = path.join(repoRoot, "node_modules/.cache/e2e-tmp");
mkdirSync(browserTmpDir, { recursive: true });
process.env.TMPDIR = browserTmpDir;

// The web app fails to boot without the generated Paraglide output, which is
// gitignored, so a clean checkout would otherwise 500 on every route.
const paraglideEntry = path.join(
	repoRoot,
	"packages/i18n/src/paraglide/messages.js",
);
if (!existsSync(paraglideEntry)) {
	execFileSync("pnpm", ["--filter", "@bittery/i18n", "run", "build"], {
		cwd: repoRoot,
		stdio: "inherit",
	});
}

// tests/e2e-launch.mjs builds this too, but Playwright starts both API
// `webServer`s at once and the second would then block on cargo's target-dir
// lock for the whole of the first build; here it happens once, before either.
// CI skips this after its explicit build; workers skip it to avoid racing Cargo
// fingerprint checks when they re-import the config.
if (
	shouldBuildE2eServerBinaries({
		E2E_SERVER_BINARIES_READY: process.env.E2E_SERVER_BINARIES_READY,
		TEST_WORKER_INDEX: process.env.TEST_WORKER_INDEX,
	})
) {
	execFileSync(
		"cargo",
		[
			"build",
			"--manifest-path",
			"apps/server/Cargo.toml",
			"--bin",
			"bittery-server",
			"--bin",
			"migrate",
		],
		{ cwd: repoRoot, stdio: "inherit" },
	);
}

// The API server is `cargo build`-ed on first boot. CI pre-builds it in a step
// of its own, but a cache-cold runner still has to fit a full debug build here.
const API_SERVER_TIMEOUT = process.env.CI ? 900000 : 300000;
// The web app compiles its module graph on the first request, which is far
// slower on a shared CI runner than on a dev machine.
const WEB_APP_TIMEOUT = process.env.CI ? 300000 : 180000;

function apiServerEnv(options: {
	port: number;
	database: string;
	outboxPath: string;
	sendsMail: boolean;
}): Record<string, string> {
	return {
		...E2E_SERVER_RATE_LIMITS,
		HOST: "127.0.0.1",
		PORT: String(options.port),
		DATABASE_URL: `${E2E_POSTGRES_BASE_URL}/${options.database}`,
		// With the postgres rate-limit adapter below, every auth request holds a
		// second connection for the limiter write; the default pool of 5 queues on
		// sqlx's acquire timeout and surfaces as intermittent 500s.
		DATABASE_MAX_CONNECTIONS: "25",
		NODE_ENV: "test",
		// Specs read the log file, where colour codes would split what they look for.
		NO_COLOR: "1",
		BITTERY_ENABLE_DEV_AUTH_STUBS: String(options.sendsMail),
		BITTERY_DEV_MAIL_OUTBOX: options.outboxPath,
		JWT_SECRET: "e2e-jwt-secret-not-used-outside-tests",
		BITTERY_STORAGE_ENDPOINT: OBJECT_STORAGE_ENDPOINT,
		BITTERY_STORAGE_BUCKET: "bittery-e2e",
		BITTERY_STORAGE_CDN_URL: `${OBJECT_STORAGE_ENDPOINT}/bittery-e2e`,
		BITTERY_STORAGE_ACCESS_KEY_ID: "e2e-access-key",
		BITTERY_STORAGE_SECRET_ACCESS_KEY: "e2e-secret-key",
		BITTERY_STORAGE_REGION: "auto",
		CORS_ORIGIN: WEB_APP_URL,
		BITTERY_DOOR_KEY: E2E_DOOR_KEY,
		WEB_APP_URL,
		// Postgres-backed limits keep the run off the shared valkey, which the dev
		// stack also uses and which no `--fresh` reset would clear.
		RATE_LIMIT_ADAPTER: "postgres",
		RATE_LIMIT_REDIS_URL: "",
		REDIS_URL: "",
		TRUST_PROXY_MODE: "none",
	};
}

const API_PORT = 3010;
const EMPTY_API_PORT = 3020;
const WEB_PORT = 3011;
const WEB_APP_URL = `http://localhost:${WEB_PORT}`;

const OBJECT_STORAGE_PORT = 3030;
const OBJECT_STORAGE_ENDPOINT = `http://127.0.0.1:${OBJECT_STORAGE_PORT}`;

function apiServer(name: string, port: number, database: string) {
	const diagnosticLog = path.join(browserTmpDir, `${name}.log`);
	return {
		// `exec` preserves the launcher's real-server PID while the redirection gives
		// behavioral E2E assertions access to the exact diagnostics the Server emitted.
		command: `exec node tests/e2e-launch.mjs > ${JSON.stringify(diagnosticLog)} 2>&1`,
		url: `http://localhost:${port}/healthz`,
		// Never true, not even locally: a reused server keeps its own
		// environment, which silently drops the rate-limit overrides and the
		// mail outbox. See tests/e2e-server-env.ts.
		reuseExistingServer: false,
		timeout: API_SERVER_TIMEOUT,
		stdout: "pipe" as const,
		stderr: "pipe" as const,
		env: apiServerEnv({
			port,
			database,
			outboxPath:
				port === API_PORT ? MAIL_OUTBOX_PATH : `${MAIL_OUTBOX_PATH}.${name}`,
			sendsMail: port === API_PORT,
		}),
	};
}

export default defineConfig({
	testDir: "./tests/e2e",
	// Parallelism here is file-level, not test-level: this pins a spec file to a
	// single worker, which is what keeps the 16 shared `beforeAll` accounts and
	// import-export.spec.ts's ordered-not-independent tests correct.
	fullyParallel: false,
	forbidOnly: !!process.env.CI,
	retries: process.env.CI ? 2 : 0,
	// A worker is a whole Chromium doing 600k-iteration PBKDF2, and they all share
	// one single-process Vite dev server that compiles routes on demand; starving
	// it surfaces as a route that never renders, not as a failed assertion.
	// Deliberately a constant, not os.cpus(): the knee sits well below the core
	// count because Vite, the API server and Postgres want the same cores.
	workers: Number(process.env.E2E_WORKERS) || 2,
	reporter: [
		["list"],
		["html", { outputFolder: "playwright-report", open: "never" }],
	],
	// SRP auth is slow, and specs on the default get 15-30% slower under worker
	// contention; the headroom is free on a passing test.
	timeout: 90000,
	expect: {
		timeout: 10000,
	},
	use: {
		...devices["Desktop Chrome"],
		baseURL: WEB_APP_URL,
		// Every browser has been here before, also those that a spec opens itself. `door.spec.ts` has the
		// ones that have not.
		storageState: KNOWS_THE_ADDRESS,
		trace: "on-first-retry",
		screenshot: "only-on-failure",
		// `retain-on-failure` still records everything first, including each of the
		// ~120 extra BrowserContexts the specs open - an ffmpeg per context, and a
		// blocking file finalize on every close.
		video: process.env.CI ? "on-first-retry" : "off",
		actionTimeout: 15000,
		navigationTimeout: 30000,
	},
	webServer: [
		{
			command: "node tests/e2e-object-storage.mjs",
			url: `${OBJECT_STORAGE_ENDPOINT}/healthz`,
			reuseExistingServer: false,
			timeout: 30000,
			env: { E2E_OBJECT_STORAGE_PORT: String(OBJECT_STORAGE_PORT) },
		},
		apiServer("api", API_PORT, DEFAULT_E2E_DATABASE),
		apiServer("empty-api", EMPTY_API_PORT, EMPTY_E2E_DATABASE),
		{
			command: `pnpm exec vite dev --port ${WEB_PORT} --strictPort`,
			url: `${WEB_APP_URL}/login`,
			reuseExistingServer: false,
			timeout: WEB_APP_TIMEOUT,
			env: {
				BITTERY_DEV_SERVER: `http://localhost:${API_PORT}`,
				VITE_DISABLE_DEVTOOLS: "true",
				// Unprefixed on purpose - vite.config.ts reads it to configure the dev
				// server (HMR off, deps pre-bundled), and it never reaches client code.
				E2E: "1",
			},
		},
	],
});
