// Exercise the actual programs in the bundle. Keep the previous version and the
// upgraded cluster in test directories, never in the release resources.
// node scripts/test-postgres.mjs <rust-target> [--dev]     with --dev it compiles faster, for CI
import { execFileSync } from "node:child_process";
import { cpSync, mkdirSync, mkdtempSync, rmSync } from "node:fs";
import { join } from "node:path";
import { archive, microsoftDlls } from "./prepare-postgres.mjs";

const previous = {
	"aarch64-apple-darwin":
		"2f752033b208f9a6a12ef64a9ee23bf19149cff160841980db1e221bf7d24809",
	"x86_64-pc-windows-msvc":
		"11c843939c303aceb70ad79d4c3c27da4b7dec2ffb2d5022ec8edd501517b21b",
	"x86_64-unknown-linux-gnu":
		"af316b6e42266ec0a153bdc9194e0b1b5f12c9ce4f0b13d9a96dfca77d9aaecc",
};
const target = process.argv[2];
const build = join(import.meta.dirname, "../src-tauri/target");
const bytes = await archive(
	target,
	join(build, "archives"),
	"17.12.0",
	previous,
);
const test = mkdtempSync(join(build, "check-postgres-"));
try {
	const old = join(test, "previous");
	cpSync(join(build, "bundle-resources/postgresql"), test, { recursive: true });
	mkdirSync(old);
	execFileSync("tar", ["-xzf", "-", "--strip-components=1"], {
		cwd: old,
		input: bytes,
	});
	if (target.includes("windows")) {
		for (const dll of microsoftDlls)
			cpSync(join(test, "bin", dll), join(old, "bin", dll));
	}
	// Built on Debian 12, these need a newer glibc than Ubuntu 22.04 has. Use the ones of the system, as the bundle does.
	if (target.includes("linux")) {
		for (const name of ["libstdc++.so.6", "libgcc_s.so.1"])
			rmSync(join(old, "lib", name));
	}
	execFileSync(
		"cargo",
		[
			"test",
			"--locked",
			...(process.argv[3] === "--dev" ? [] : ["--release"]),
			"--target",
			target,
			"--target-dir",
			build,
			"--manifest-path",
			join(import.meta.dirname, "../../server/Cargo.toml"),
			"--lib",
			"data_folder::postgres::tests",
			"--",
			"--include-ignored",
			"--test-threads=1",
		],
		{
			stdio: "inherit",
			env: { ...process.env, BITTERY_POSTGRES_BIN: join(test, "bin") },
		},
	);
} finally {
	rmSync(test, { recursive: true, force: true });
}
