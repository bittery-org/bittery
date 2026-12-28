import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import { dirname, join } from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";
import { resolveBuildPlatform } from "./build-platform.mjs";

const desktopDir = join(dirname(fileURLToPath(import.meta.url)), "..");
const repositoryDir = join(desktopDir, "..", "..");

const platformResources = [
	["linux", "bittery-native-host"],
	["macos", "bittery-native-host"],
	["windows", "bittery-native-host.exe"],
];

test("desktop bundles the recipient page, PostgreSQL, the native messaging host and the licences at the resource root", async () => {
	for (const [platform, binaryName] of platformResources) {
		const configPath = join(
			desktopDir,
			"src-tauri",
			`bundle.${platform}.conf.json`,
		);
		const config = JSON.parse(await readFile(configPath, "utf8"));

		assert.deepEqual(config.bundle?.resources, {
			"target/bundle-resources/recipient": "recipient",
			"target/bundle-resources/postgresql": "postgresql",
			[`target/bundle-resources/${binaryName}`]: binaryName,
			"target/bundle-resources/licenses.txt": "licenses.txt",
		});
	}
});

test("Windows releases only build the published NSIS installer", async () => {
	const config = JSON.parse(
		await readFile(
			join(desktopDir, "src-tauri", "bundle.windows.conf.json"),
			"utf8",
		),
	);

	assert.deepEqual(config.bundle?.targets, ["nsis"]);
});

test("a release compiles everything before the secrets for signing are there", async () => {
	const workflow = await readFile(
		join(repositoryDir, ".github", "workflows", "release.yml"),
		"utf8",
	);
	const [compiles, signs, bundles] = [
		"name: Build desktop app",
		"name: Prepare signing for macOS",
		"name: Bundle desktop app",
	].map((step) => workflow.indexOf(step));

	assert.ok(-1 < compiles && compiles < signs && signs < bundles);
	const built = workflow.slice(compiles, signs);
	assert.match(
		built,
		/gh attestation verify .*--repo theseus-rs\/postgresql-binaries/,
	);
	assert.match(built, /cargo test .* local_first_password -- --ignored/);
	assert.doesNotMatch(
		workflow.slice(workflow.indexOf("  build-desktop:"), signs),
		/secrets\.\w+ \}\}/,
	);
	assert.doesNotMatch(
		workflow.slice(signs, workflow.indexOf("  build-extension:")),
		/cargo |tauri build|pnpm install|prepare-native-host/,
	);
	for (const [platform] of platformResources)
		assert.ok(workflow.includes(`bundle_config: bundle.${platform}.conf.json`));
});

test("the Tauri build script does not claim that an environment variable bundles files", async () => {
	const buildScript = await readFile(
		join(desktopDir, "src-tauri", "build.rs"),
		"utf8",
	);

	assert.doesNotMatch(buildScript, /NATIVE_HOST_BINARY_PATH|will be bundled/);
});

test("local desktop release builds select a native-host bundle config", async () => {
	const packageJson = JSON.parse(
		await readFile(join(desktopDir, "package.json"), "utf8"),
	);
	const buildScript = await readFile(
		join(desktopDir, "scripts", "build-desktop.mjs"),
		"utf8",
	);

	assert.equal(
		packageJson.scripts["build:app"],
		"node scripts/build-desktop.mjs",
	);
	assert.match(buildScript, /bundle\.\$\{platform\}\.conf\.json/);
});

test("local desktop builds select configs for both target argument forms", () => {
	assert.equal(
		resolveBuildPlatform(["--target", "aarch64-apple-darwin"], "linux"),
		"macos",
	);
	assert.equal(
		resolveBuildPlatform(["--target=x86_64-pc-windows-msvc"], "linux"),
		"windows",
	);
	assert.equal(resolveBuildPlatform([], "darwin"), "macos");
});

test("the signed Mac app can request the Wi-Fi identifier and scan a pairing code", async () => {
	const root = join(desktopDir, "src-tauri");
	const config = JSON.parse(
		await readFile(join(root, "bundle.macos.conf.json"), "utf8"),
	);
	assert.equal(
		config.bundle.macOS.entitlements,
		"private-access.entitlements.plist",
	);
	const grants = await readFile(
		join(root, config.bundle.macOS.entitlements),
		"utf8",
	);
	assert.deepEqual(
		[...grants.matchAll(/<key>([^<]+)<\/key>\s*<true\s*\/>/g)]
			.map(([, name]) => name)
			.sort(),
		[
			"com.apple.security.device.camera",
			"com.apple.security.personal-information.location",
		],
	);
	const info = await readFile(join(root, "Info.plist"), "utf8");
	assert.match(info, /<key>NSLocationUsageDescription<\/key>/);
	assert.match(info, /<key>NSCameraUsageDescription<\/key>/);
});
