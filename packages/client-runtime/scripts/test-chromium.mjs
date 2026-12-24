import { spawnSync } from "node:child_process";
import { mkdtempSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";

const allSuites = [
	"tests/web-device-timer.chromium.test.ts",
	"tests/web-create-vault.chromium.test.ts",
	"../../apps/web/tests/browser/runtime-import-progress.chromium.test.ts",
];
const selectors = new Map([
	["device-timer", ["tests/web-device-timer.chromium.test.ts"]],
	["create-vault", ["tests/web-create-vault.chromium.test.ts"]],
]);
const requestedSelector = process.argv.slice(2);
const suites =
	requestedSelector.length === 0
		? allSuites
		: requestedSelector.length === 1
			? selectors.get(requestedSelector[0])
			: undefined;

if (suites === undefined) {
	console.error(
		"Usage: node ./scripts/test-chromium.mjs [device-timer|create-vault]",
	);
	process.exit(2);
}

let bindingsRoot;
if (suites.some((suite) => suite.startsWith("tests/"))) {
	bindingsRoot = mkdtempSync(
		join(process.env.TMPDIR ?? tmpdir(), "bittery-test-bindings."),
	);
	const built = spawnSync("./scripts/build-web-bindings.sh", [bindingsRoot], {
		stdio: "inherit",
		env: { ...process.env, BITTERY_BINDING_TEST_HARNESS: "1" },
	});
	if (built.error) throw built.error;
	if (built.status !== 0) {
		rmSync(bindingsRoot, { recursive: true, force: true });
		process.exit(built.status ?? 1);
	}
}

// Every suite launches Chromium through tests/support/chromium.ts, which forces new headless
// mode, so the gate needs no display server and runs the same way on macOS and Linux.
// Suites run one at a time: each owns local fixture servers and Chromium processes.
// Playwright's debug mode opens its Inspector and forces headed launches, and the Selenium
// variables send launches to a remote grid; the gate never passes either on to a suite.
const {
	PWDEBUG: _debug,
	npm_config_pwdebug: _npmDebug,
	npm_package_config_pwdebug: _packageDebug,
	SELENIUM_REMOTE_URL: _seleniumUrl,
	SELENIUM_REMOTE_CAPABILITIES: _seleniumCapabilities,
	...suiteEnvironment
} = process.env;
for (const suite of suites) {
	const result = spawnSync("bun", ["test", suite], {
		stdio: "inherit",
		env: {
			...suiteEnvironment,
			...(bindingsRoot === undefined
				? {}
				: {
						BITTERY_TEST_BINDINGS_ROOT: bindingsRoot,
					}),
		},
	});
	if (result.error) throw result.error;
	if (result.status !== 0) {
		if (bindingsRoot !== undefined)
			rmSync(bindingsRoot, { recursive: true, force: true });
		process.exit(result.status ?? 1);
	}
}

if (bindingsRoot !== undefined)
	rmSync(bindingsRoot, { recursive: true, force: true });
