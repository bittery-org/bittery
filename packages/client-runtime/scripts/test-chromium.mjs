import { spawnSync } from "node:child_process";
import { mkdtempSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";

const allSuites = [
	"tests/web-device-timer.chromium.test.ts",
	"tests/web-account-lease.chromium.test.ts",
	"tests/web-binary-transfer.chromium.test.ts",
	"tests/web-attachment-download-sink.chromium.test.ts",
	"tests/web-attachment-upload.chromium.test.ts",
	"tests/web-attachment-artifact-recovery.chromium.test.ts",
	"tests/web-attachment-sweep-close.chromium.test.ts",
	"tests/opfs-upload-spool.chromium.test.ts",
	"tests/web-vault-image-artifact.chromium.test.ts",
	"tests/web-vault-image-http.chromium.test.ts",
	"tests/web-create-vault.chromium.test.ts",
	"../../apps/web/tests/browser/runtime-import-progress.chromium.test.ts",
];
const selectors = new Map([
	["device-timer", ["tests/web-device-timer.chromium.test.ts"]],
	["binary-transfer", ["tests/web-binary-transfer.chromium.test.ts"]],
	[
		"attachment-download-sink",
		["tests/web-attachment-download-sink.chromium.test.ts"],
	],
	["attachment-upload", ["tests/web-attachment-upload.chromium.test.ts"]],
	[
		"attachment-artifact",
		[
			"tests/web-attachment-artifact-recovery.chromium.test.ts",
			"tests/web-attachment-sweep-close.chromium.test.ts",
		],
	],
	["vault-image-artifact", ["tests/web-vault-image-artifact.chromium.test.ts"]],
	["vault-image-http", ["tests/web-vault-image-http.chromium.test.ts"]],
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
		"Usage: node ./scripts/test-chromium.mjs [device-timer|binary-transfer|attachment-download-sink|attachment-upload|attachment-artifact|vault-image-artifact|vault-image-http|create-vault]",
	);
	process.exit(2);
}

let joinedUploadBindingsRoot;
if (
	suites.some((suite) =>
		[
			"tests/web-device-timer.chromium.test.ts",
			"tests/web-attachment-upload.chromium.test.ts",
			"tests/web-attachment-artifact-recovery.chromium.test.ts",
			"tests/web-attachment-sweep-close.chromium.test.ts",
			"tests/web-create-vault.chromium.test.ts",
		].includes(suite),
	)
) {
	joinedUploadBindingsRoot = mkdtempSync(
		join(process.env.TMPDIR ?? tmpdir(), "bittery-joined-upload-bindings."),
	);
	const built = spawnSync(
		"./scripts/build-web-bindings.sh",
		[joinedUploadBindingsRoot],
		{
			stdio: "inherit",
			env: { ...process.env, BITTERY_BINDING_TEST_HARNESS: "1" },
		},
	);
	if (built.error) throw built.error;
	if (built.status !== 0) {
		rmSync(joinedUploadBindingsRoot, { recursive: true, force: true });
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
			...(joinedUploadBindingsRoot === undefined
				? {}
				: {
						BITTERY_JOINED_UPLOAD_BINDINGS_ROOT: joinedUploadBindingsRoot,
					}),
		},
	});
	if (result.error) throw result.error;
	if (result.status !== 0) {
		if (joinedUploadBindingsRoot !== undefined)
			rmSync(joinedUploadBindingsRoot, { recursive: true, force: true });
		process.exit(result.status ?? 1);
	}
}

if (joinedUploadBindingsRoot !== undefined)
	rmSync(joinedUploadBindingsRoot, { recursive: true, force: true });
