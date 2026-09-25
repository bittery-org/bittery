import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import {
	access,
	chmod,
	mkdir,
	mkdtemp,
	readdir,
	readFile,
	rm,
	writeFile,
} from "node:fs/promises";
import { tmpdir } from "node:os";
import path from "node:path";
import test from "node:test";

const repositoryRoot = path.resolve(import.meta.dirname, "..");
const packageRoot = path.join(repositoryRoot, "packages/client-runtime");
const runnerPath = path.join(packageRoot, "scripts/test-chromium.mjs");
const testsRoot = path.join(packageRoot, "tests");
const launchHelperPath = path.join(testsRoot, "support/chromium.ts");
const launchEnvironmentPath = path.join(
	testsRoot,
	"support/chromium-environment.ts",
);

// A PATH holding only the fixture tools and Node itself: no Xvfb, no real Bun.
function isolatedPath(fixtureDirectory) {
	return [fixtureDirectory, path.dirname(process.execPath)].join(
		path.delimiter,
	);
}

function withoutDisplay(environment) {
	const { DISPLAY: _display, WAYLAND_DISPLAY: _wayland, ...rest } = environment;
	return rest;
}

async function writeDisplayWrapperTrap(fixtureDirectory, logPath) {
	for (const tool of ["xvfb-run", "Xvfb"]) {
		const toolPath = path.join(fixtureDirectory, tool);
		await writeFile(
			toolPath,
			`#!/usr/bin/env node
import { appendFileSync } from "node:fs";
appendFileSync(${JSON.stringify(logPath)}, JSON.stringify({ displayWrapper: ${JSON.stringify(tool)} }) + "\\n");
process.exit(97);
`,
		);
		await chmod(toolPath, 0o755);
	}
}

test("client Runtime Chromium acceptance is one serial CI gate that needs no display server", async (context) => {
	const fixtureDirectory = await mkdtemp(
		path.join(tmpdir(), "bittery-chromium-ci-"),
	);
	context.after(() => rm(fixtureDirectory, { recursive: true, force: true }));
	const logPath = path.join(fixtureDirectory, "invocations.jsonl");
	const lockPath = path.join(fixtureDirectory, "active.lock");
	const bunPath = path.join(fixtureDirectory, "bun");
	const buildLogPath = path.join(fixtureDirectory, "build.json");
	const scriptsDirectory = path.join(fixtureDirectory, "scripts");
	await mkdir(scriptsDirectory);
	const buildPath = path.join(scriptsDirectory, "build-web-bindings.sh");
	await writeFile(
		buildPath,
		`#!/usr/bin/env node
const { writeFileSync } = require("node:fs");
writeFileSync(process.env.BITTERY_CHROMIUM_BUILD_LOG, JSON.stringify({
  args: process.argv.slice(2),
  harness: process.env.BITTERY_BINDING_TEST_HARNESS,
}), { flag: "wx" });
`,
	);
	await chmod(buildPath, 0o755);
	await writeFile(
		bunPath,
		`#!/usr/bin/env node
import { appendFileSync, closeSync, openSync, rmSync } from "node:fs";
const logPath = process.env.BITTERY_CHROMIUM_GATE_LOG;
const lockPath = process.env.BITTERY_CHROMIUM_GATE_LOCK;
let lock;
try {
  lock = openSync(lockPath, "wx");
} catch {
  appendFileSync(logPath, JSON.stringify({ concurrent: true }) + "\\n");
  process.exit(91);
}
const invocation = { args: process.argv.slice(2), bindings: process.env.BITTERY_JOINED_UPLOAD_BINDINGS_ROOT, display: process.env.DISPLAY ?? null };
appendFileSync(logPath, JSON.stringify({ event: "start", ...invocation }) + "\\n");
await new Promise((resolve) => setTimeout(resolve, 20));
appendFileSync(logPath, JSON.stringify({ event: "end", ...invocation }) + "\\n");
closeSync(lock);
rmSync(lockPath);
`,
	);
	await chmod(bunPath, 0o755);
	await writeDisplayWrapperTrap(fixtureDirectory, logPath);

	const result = spawnSync(process.execPath, [runnerPath], {
		// Exercise orchestration against controlled tools. The actual Chromium gate below this
		// script test still builds and runs the real combined Worker/Core once.
		cwd: fixtureDirectory,
		encoding: "utf8",
		env: {
			...withoutDisplay(process.env),
			BITTERY_CHROMIUM_GATE_LOCK: lockPath,
			BITTERY_CHROMIUM_GATE_LOG: logPath,
			BITTERY_CHROMIUM_BUILD_LOG: buildLogPath,
			PATH: isolatedPath(fixtureDirectory),
		},
	});
	assert.equal(result.status, 0, result.stderr || result.stdout);
	const build = JSON.parse(await readFile(buildLogPath, "utf8"));
	assert.equal(build.harness, "1");
	assert.equal(build.args.length, 1);
	assert.match(
		path.basename(build.args[0]),
		/^bittery-joined-upload-bindings\./,
	);
	await assert.rejects(access(build.args[0]), { code: "ENOENT" });

	const invocations = (await readFile(logPath, "utf8"))
		.trim()
		.split("\n")
		.map((line) => JSON.parse(line));
	assert.deepEqual(
		invocations,
		[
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
		].flatMap((suite) =>
			["start", "end"].map((event) => ({
				event,
				args: ["test", suite],
				bindings: build.args[0],
				display: null,
			})),
		),
	);
});

test("the public binary-transfer Chromium alias runs its one suite directly", async (context) => {
	const fixtureDirectory = await mkdtemp(
		path.join(tmpdir(), "bittery-binary-chromium-ci-"),
	);
	context.after(() => rm(fixtureDirectory, { recursive: true, force: true }));
	const logPath = path.join(fixtureDirectory, "invocation.jsonl");
	const bunPath = path.join(fixtureDirectory, "bun");
	await writeFile(
		bunPath,
		`#!/usr/bin/env node
import { appendFileSync } from "node:fs";
appendFileSync(process.env.BITTERY_CHROMIUM_GATE_LOG, JSON.stringify({ bun: process.argv.slice(2) }) + "\\n");
`,
	);
	await chmod(bunPath, 0o755);
	await writeDisplayWrapperTrap(fixtureDirectory, logPath);

	const selected = spawnSync(
		process.execPath,
		[runnerPath, "binary-transfer"],
		{
			cwd: packageRoot,
			encoding: "utf8",
			env: {
				...withoutDisplay(process.env),
				BITTERY_CHROMIUM_GATE_LOG: logPath,
				PATH: isolatedPath(fixtureDirectory),
			},
		},
	);
	assert.equal(selected.status, 0, selected.stderr || selected.stdout);
	assert.deepEqual(
		(await readFile(logPath, "utf8"))
			.trim()
			.split("\n")
			.map((line) => JSON.parse(line)),
		[{ bun: ["test", "tests/web-binary-transfer.chromium.test.ts"] }],
	);

	const runtimePackage = JSON.parse(
		await readFile(path.join(packageRoot, "package.json"), "utf8"),
	);
	assert.equal(
		runtimePackage.scripts["test:binary-transfer:chromium"],
		"node ./scripts/test-chromium.mjs binary-transfer",
	);
});

test("root check:ci reaches the named client Runtime Chromium acceptance gate", async () => {
	const rootPackage = JSON.parse(
		await readFile(path.join(repositoryRoot, "package.json"), "utf8"),
	);
	const runtimePackage = JSON.parse(
		await readFile(path.join(packageRoot, "package.json"), "utf8"),
	);

	assert.equal(
		runtimePackage.scripts["test:chromium"],
		"node ./scripts/test-chromium.mjs",
	);
	assert.equal(
		rootPackage.scripts["check:ci"].match(
			/pnpm --filter @bittery\/client-runtime run test:chromium/g,
		)?.length,
		1,
	);
});

async function sourceFiles(directory) {
	const entries = await readdir(directory, {
		recursive: true,
		withFileTypes: true,
	});
	return entries
		.filter((entry) => entry.isFile() && /\.(?:[cm]?[jt]sx?)$/.test(entry.name))
		.map((entry) => path.join(entry.parentPath, entry.name));
}

const forbiddenOutsideHelper = [
	[/\bheadless["'\x60]?\s*:/, "sets a headless launch option"],
	[/--?(?:no-)?headless|--headed/i, "overrides the headless command line"],
	[/\bPWDEBUG\b|pwdebug/i, "enables Playwright debug mode"],
	[/SELENIUM_REMOTE/, "sends launches to a remote Selenium grid"],
	[
		/\b(?:chromium|firefox|webkit)\s*\.\s*(?:launch\w*|connect\w*)\b/,
		"launches Playwright directly",
	],
	[
		/\blaunchPersistentContext\b|\bconnectOverCDP\b/,
		"launches Playwright directly",
	],
];
// Type-only imports and re-exports are erased; any other string naming Playwright could load it.
const typeOnlyModuleStatement =
	/\b(?:import|export)\s+type\b[^;]*?\bfrom\s*(["'])[^"'\n]*\1\s*;?/g;
const playwrightStringLiteral =
	/(["'\x60])[^"'\x60\n]*playwright[^"'\x60\n]*\1/;

function launchViolations(relative, source) {
	const violations = forbiddenOutsideHelper
		.filter(([pattern]) => pattern.test(source))
		.map(([, reason]) => `${relative}: ${reason}`);
	if (playwrightStringLiteral.test(source.replace(typeOnlyModuleStatement, "")))
		violations.push(`${relative}: names Playwright outside a type-only import`);
	return violations;
}

test("every Chromium launch in the gate goes through the forced-headless helper", async () => {
	const files = [
		...(await sourceFiles(testsRoot)),
		...(await sourceFiles(path.join(repositoryRoot, "apps/web/tests/browser"))),
	];
	assert.ok(files.includes(launchHelperPath));
	assert.ok(
		files.includes(
			path.join(
				repositoryRoot,
				"apps/web/tests/browser/runtime-import-progress.chromium.test.ts",
			),
		),
	);
	const violations = [];
	for (const file of files) {
		if (file === launchHelperPath || file === launchEnvironmentPath) continue;
		const source = await readFile(file, "utf8");
		violations.push(
			...launchViolations(path.relative(repositoryRoot, file), source),
		);
	}
	const helper = await readFile(launchHelperPath, "utf8");
	if (/\bheadless["'\x60]?\s*:(?!\s*true\b)/.test(helper))
		violations.push("support/chromium.ts: headless option other than true");
	const runner = await readFile(runnerPath, "utf8");
	if (/xvfb/i.test(runner) || /--headed|\bDISPLAY\b/.test(runner))
		violations.push("test-chromium.mjs: display-server dependency");
	assert.deepEqual(violations, []);
});

test("the launch guard recognizes every way around the helper", () => {
	for (const source of [
		'import { chromium } from "playwright";',
		"import pw from '@playwright/test';",
		'import {\n\ttype Page,\n\tchromium,\n} from "../x/playwright/index.mjs";',
		'import "playwright";',
		'export { chromium } from "playwright";',
		'const pw = await import("playwright");',
		'type P = import("playwright").Page;',
		'const pw = require("playwright");',
		"launch({ headless: false });",
		'launch({ "headless": true });',
		'launch({ args: ["--headless=old"] });',
		"process.env.PWDEBUG = '1';",
		"await browserType.launchPersistentContext(dir);",
		'const { chromium } = createRequire(import.meta.url)("../../../../apps/extension/node_modules/playwright/index.js");',
		"const name = `playwright`;",
		'import type { Page } from "playwright";\nconst pw = await import("playwright-core");',
		"process.env.SELENIUM_REMOTE_URL = 'http://grid';",
	])
		assert.notDeepEqual(launchViolations("probe.ts", source), [], source);
	assert.deepEqual(
		launchViolations(
			"probe.ts",
			'import type { Page } from "playwright";\nimport type {\n\tBrowserContext,\n} from "playwright";\nexport type { Browser } from "playwright";\n// Playwright is only reached through the helper.\nimport { launchHeadlessChromium } from "./support/chromium";\nawait launchHeadlessChromium();',
		),
		[],
	);
});

const debugVariables = [
	"PWDEBUG",
	"npm_config_pwdebug",
	"npm_package_config_pwdebug",
	"SELENIUM_REMOTE_URL",
	"SELENIUM_REMOTE_CAPABILITIES",
];

test("the Chromium launch helper forces new headless mode and rejects headed overrides", async (context) => {
	const saved = Object.fromEntries(
		debugVariables.map((name) => [name, process.env[name]]),
	);
	context.after(() => {
		for (const [name, value] of Object.entries(saved)) {
			if (value === undefined) delete process.env[name];
			else process.env[name] = value;
		}
	});
	for (const name of debugVariables) delete process.env[name];
	const helper = await import(launchHelperPath);
	assert.deepEqual(helper.forcedHeadlessOptions(), {
		headless: true,
		channel: "chromium",
	});
	assert.deepEqual(helper.forcedHeadlessOptions({ args: ["--no-sandbox"] }), {
		args: ["--no-sandbox"],
		headless: true,
		channel: "chromium",
	});
	assert.deepEqual(
		helper.forcedHeadlessOptions({ ignoreDefaultArgs: ["--mute-audio"] }),
		{
			ignoreDefaultArgs: ["--mute-audio"],
			headless: true,
			channel: "chromium",
		},
	);
	for (const options of [
		{ headless: false },
		{ headless: true },
		{ channel: "chrome" },
		{ executablePath: "/usr/bin/chromium" },
		{ devtools: true },
		{ ignoreDefaultArgs: true },
		{ ignoreDefaultArgs: 1 },
		{ ignoreDefaultArgs: "yes" },
		{ ignoreDefaultArgs: ["--headless"] },
		{ ignoreDefaultArgs: ["-HEADLESS"] },
		{ args: ["--headless=old"] },
		{ args: ["--no-headless"] },
		{ args: ["-Headless"] },
	])
		assert.throws(
			() => helper.forcedHeadlessOptions(options),
			/new headless mode|--headless|default argument/,
			JSON.stringify(options),
		);

	for (const name of ["PWDEBUG", "npm_config_pwdebug"]) {
		for (const value of ["", "0", "false", "console"]) {
			process.env[name] = value;
			assert.doesNotThrow(
				() => helper.forcedHeadlessOptions(),
				`${name}=${value}`,
			);
		}
		for (const value of ["1", "true", "inspector"]) {
			process.env[name] = value;
			assert.throws(
				() => helper.forcedHeadlessOptions(),
				/Playwright Inspector/,
				`${name}=${value}`,
			);
		}
		delete process.env[name];
	}
	const packageDebug = "npm_package_config_pwdebug";
	process.env[packageDebug] = "1";
	assert.throws(() => helper.forcedHeadlessOptions(), /Playwright Inspector/);
	delete process.env[packageDebug];
	for (const [name, value] of [
		["SELENIUM_REMOTE_URL", "http://127.0.0.1:4444/wd/hub"],
		["SELENIUM_REMOTE_CAPABILITIES", "{}"],
	]) {
		process.env[name] = value;
		assert.throws(
			() => helper.forcedHeadlessOptions(),
			new RegExp(`unset ${name}`),
		);
		delete process.env[name];
	}
});

test("the launch helper refuses a headed or remote environment before Playwright loads", () => {
	for (const [name, value] of [
		["PWDEBUG", "1"],
		["SELENIUM_REMOTE_URL", "http://127.0.0.1:4444/wd/hub"],
	]) {
		// A fresh process proves the check runs at module load, not only per launch.
		const result = spawnSync(
			process.execPath,
			[
				"--input-type=module",
				"-e",
				`await import(${JSON.stringify(launchHelperPath)});`,
			],
			{
				encoding: "utf8",
				env: {
					...Object.fromEntries(
						Object.entries(process.env).filter(
							([key]) => !debugVariables.includes(key),
						),
					),
					[name]: value,
				},
			},
		);
		assert.notEqual(result.status, 0, name);
		assert.match(result.stderr, new RegExp(`unset ${name}`), name);
	}
});

test("the runner never passes Playwright debug mode or a remote grid to a suite", async (context) => {
	const fixtureDirectory = await mkdtemp(
		path.join(tmpdir(), "bittery-chromium-debug-"),
	);
	context.after(() => rm(fixtureDirectory, { recursive: true, force: true }));
	const logPath = path.join(fixtureDirectory, "environment.json");
	const bunPath = path.join(fixtureDirectory, "bun");
	await writeFile(
		bunPath,
		`#!/usr/bin/env node
import { writeFileSync } from "node:fs";
writeFileSync(process.env.BITTERY_CHROMIUM_GATE_LOG, JSON.stringify(Object.keys(process.env).filter((name) => /pwdebug|selenium_remote/i.test(name))));
`,
	);
	await chmod(bunPath, 0o755);
	const result = spawnSync(process.execPath, [runnerPath, "binary-transfer"], {
		cwd: packageRoot,
		encoding: "utf8",
		env: {
			...withoutDisplay(process.env),
			PWDEBUG: "1",
			npm_config_pwdebug: "1",
			npm_package_config_pwdebug: "1",
			SELENIUM_REMOTE_URL: "http://127.0.0.1:4444/wd/hub",
			SELENIUM_REMOTE_CAPABILITIES: "{}",
			BITTERY_CHROMIUM_GATE_LOG: logPath,
			PATH: isolatedPath(fixtureDirectory),
		},
	});
	assert.equal(result.status, 0, result.stderr || result.stdout);
	assert.deepEqual(JSON.parse(await readFile(logPath, "utf8")), []);
});
