import { spawn } from "node:child_process";
import { createServer } from "node:net";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { expect } from "@playwright/test";
import { E2E_SERVER_RATE_LIMITS } from "../../../web/tests/e2e-server-env";
import { E2E_DOOR_KEY } from "../../../web/tests/fixtures/door";
import {
	E2E_POSTGRES_BASE_URL,
	EMPTY_E2E_DATABASE,
} from "../../../web/tests/fixtures/e2e-database";

const extension = fileURLToPath(new URL("../..", import.meta.url));

export async function serverAddress() {
	const socket = createServer();
	await new Promise<void>((resolve) => socket.listen(0, "127.0.0.1", resolve));
	const at = socket.address();
	if (!at || typeof at === "string")
		throw new Error("Missing test server address");
	await new Promise<void>((resolve) => socket.close(() => resolve()));
	return `http://127.0.0.1:${at.port}`;
}

/** Restart the same Server without erasing any accepted Operations. */
export async function startServer(url: string, home: string, fresh = true) {
	const bin = path.resolve(
		process.env.CARGO_TARGET_DIR ?? "../server/target",
		"debug/bittery-server",
	);
	const server = spawn(
		fresh ? "node" : bin,
		fresh ? ["../web/tests/e2e-launch.mjs"] : [],
		{
			cwd: extension,
			stdio: ["ignore", "ignore", "inherit"],
			env: {
				...process.env,
				...E2E_SERVER_RATE_LIMITS,
				HOST: "127.0.0.1",
				PORT: new URL(url).port,
				DATABASE_URL:
					process.env.BITTERY_BROWSER_TEST_DATABASE ??
					`${E2E_POSTGRES_BASE_URL}/${EMPTY_E2E_DATABASE}`,
				NODE_ENV: "test",
				BITTERY_ENABLE_DEV_AUTH_STUBS: "false",
				BITTERY_DEV_MAIL_OUTBOX: path.join(home, "mail"),
				BITTERY_DOOR_KEY: E2E_DOOR_KEY,
				JWT_SECRET: "e2e-jwt-secret-not-used-outside-tests",
				WEB_APP_URL: url,
				TRUST_PROXY_MODE: "none",
			},
		},
	);
	const gone = new Promise<void>((resolve) =>
		server.once("exit", () => resolve()),
	);
	const stop = async () => {
		server.kill("SIGKILL");
		await gone;
	};
	try {
		await expect
			.poll(
				async () => {
					if (server.exitCode !== null)
						throw new Error("The test Server stopped.");
					return fetch(`${url}/healthz`).then(
						(response) => response.ok,
						() => false,
					);
				},
				{ timeout: 60_000 },
			)
			.toBe(true);
		return stop;
	} catch (error) {
		await stop();
		throw error;
	}
}
