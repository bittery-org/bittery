// What signs a program of a release, or nothing as long as there is no certificate for that system.
// RELEASING.md says where the values come from. Tauri signs what it builds itself, but not the native
// host, which lies among the files of the bundle.
//
//     node apps/desktop/scripts/signing.mjs <target>
//
// signs the native host that `tauri build` has left there, and prints the part of the configuration for
// `tauri bundle`.

import { execFileSync } from "node:child_process";
import { fileURLToPath, pathToFileURL } from "node:url";

/** The command without the file, which comes last. */
export function signerOf(target, env = process.env) {
	if (target.includes("apple") && env.APPLE_SIGNING_IDENTITY)
		return [
			"codesign",
			"--force",
			"--options",
			"runtime",
			"--timestamp",
			"--sign",
			env.APPLE_SIGNING_IDENTITY,
		];
	if (target.includes("windows") && env.WINDOWS_SIGNING_ACCOUNT)
		return [
			"artifact-signing-cli",
			"-e",
			env.WINDOWS_SIGNING_ENDPOINT,
			"-a",
			env.WINDOWS_SIGNING_ACCOUNT,
			"-c",
			env.WINDOWS_SIGNING_PROFILE,
			"-d",
			"Bittery",
		];
	return null;
}

/** Tauri knows how to sign for macOS by itself. For Windows it has to hear the command. */
export function signingConfig(target, env = process.env) {
	const signer = target.includes("windows") && signerOf(target, env);
	if (!signer) return {};
	const [cmd, ...args] = signer;
	return {
		bundle: { windows: { signCommand: { cmd, args: [...args, "%1"] } } },
	};
}

if (import.meta.url === pathToFileURL(process.argv[1] ?? "").href) {
	const target = process.argv[2];
	const [command, ...args] = signerOf(target) ?? [];
	if (command) {
		const name = `bittery-native-host${target.includes("windows") ? ".exe" : ""}`;
		const host = new URL(
			`../src-tauri/target/bundle-resources/${name}`,
			import.meta.url,
		);
		// Only the configuration goes to the output.
		const stdio = ["ignore", process.stderr, process.stderr];
		execFileSync(command, [...args, fileURLToPath(host)], { stdio });
	}
	console.log(JSON.stringify(signingConfig(target)));
}
