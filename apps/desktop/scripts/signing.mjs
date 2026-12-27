// What signs a program of a release, or nothing as long as there is no certificate for that system.
// RELEASING.md says where the values come from. Tauri signs what it builds itself.
//
//     node apps/desktop/scripts/signing.mjs <target>
//
// signs the native host and PostgreSQL in the resources, and prints the configuration for `tauri bundle`.

import { execFileSync } from "node:child_process";
import { existsSync, readdirSync } from "node:fs";
import { join } from "node:path";
import { pathToFileURL } from "node:url";
import { microsoftDlls } from "./prepare-postgres.mjs";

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

export function programsToSign(target, resources) {
	const name = `bittery-native-host${target.includes("windows") ? ".exe" : ""}`;
	const programs = [join(resources, name)];
	// Nothing but executables and shared libraries is staged here. Preserve Microsoft's signatures.
	const postgres = join(resources, "postgresql");
	const previous = join(postgres, "previous");
	for (const version of existsSync(previous)
		? [postgres, previous]
		: [postgres]) {
		for (const folder of ["bin", "lib"]) {
			const directory = join(version, folder);
			for (const file of readdirSync(directory))
				if (!microsoftDlls.includes(file)) programs.push(join(directory, file));
		}
	}
	return programs;
}

if (import.meta.url === pathToFileURL(process.argv[1] ?? "").href) {
	const target = process.argv[2];
	const [command, ...args] = signerOf(target) ?? [];
	if (command) {
		const resources = join(
			import.meta.dirname,
			"../src-tauri/target/bundle-resources",
		);
		// Only the configuration goes to the output.
		const stdio = ["ignore", process.stderr, process.stderr];
		for (const file of programsToSign(target, resources))
			execFileSync(command, [...args, file], { stdio });
	}
	console.log(JSON.stringify(signingConfig(target)));
}
