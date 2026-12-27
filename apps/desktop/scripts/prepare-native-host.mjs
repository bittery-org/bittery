import { execFileSync } from "node:child_process";
import { cpSync, mkdirSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { preparePostgres } from "./prepare-postgres.mjs";

const desktopDir = join(dirname(fileURLToPath(import.meta.url)), "..");
const tauriDir = join(desktopDir, "src-tauri");
const rustcVersion = execFileSync("rustc", ["-vV"], { encoding: "utf8" });
const hostTarget = rustcVersion.match(/^host: (.+)$/m)?.[1];
const target =
	process.argv[2] ?? process.env.TAURI_ENV_TARGET_TRIPLE ?? hostTarget;

if (!target) {
	throw new Error("Could not determine the Rust target triple");
}

await preparePostgres(target);

execFileSync(
	"cargo",
	[
		"build",
		"--locked",
		"--release",
		"--bin",
		"bittery-native-host",
		"--target",
		target,
	],
	{
		cwd: tauriDir,
		stdio: "inherit",
		// Tauri hands its configuration on, and that asks for the file which this makes.
		env: { ...process.env, TAURI_CONFIG: undefined },
	},
);

const binaryName = target.includes("windows")
	? "bittery-native-host.exe"
	: "bittery-native-host";
const bundleResourcesDir = join(tauriDir, "target", "bundle-resources");

mkdirSync(bundleResourcesDir, { recursive: true });
cpSync(
	join(tauriDir, "target", target, "release", binaryName),
	join(bundleResourcesDir, binaryName),
);
const licenses = join(desktopDir, "../../scripts/licenses.mjs");
writeFileSync(
	join(bundleResourcesDir, "licenses.txt"),
	execFileSync("node", [licenses, "desktop", target], {
		maxBuffer: 2 ** 30,
		stdio: ["ignore", "pipe", "inherit"],
	}),
);
