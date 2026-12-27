// The same archives as postgresql_embedded, fetched only on the build machine. Keep the
// digests here, independently of the download. The release also checks the signed provenance.
// Run on its own for development with `node scripts/prepare-postgres.mjs [rust-target]`.
import { execFileSync } from "node:child_process";
import { createHash } from "node:crypto";
import {
	chmodSync,
	cpSync,
	existsSync,
	globSync,
	mkdirSync,
	mkdtempSync,
	readdirSync,
	readFileSync,
	renameSync,
	rmSync,
	writeFileSync,
} from "node:fs";
import { join } from "node:path";
import { pathToFileURL } from "node:url";

const version = "18.7.0";
const sha256 = {
	"aarch64-apple-darwin":
		"86456c0ed99d2466524eaa074db6580cf7d748b91042e252c83eaca9a9d216e7",
	"x86_64-pc-windows-msvc":
		"6e054adb854dbed1f78f9933a1c65737d85a47d2446ce0e9b5f055fb3794fe5c",
	"x86_64-unknown-linux-gnu":
		"53ca01952cb581145e4fb16b6b3b675da345a82879f350707b9f65863a0642f4",
};

export async function archive(
	target,
	cache,
	release = version,
	checksums = sha256,
) {
	if (!Object.hasOwn(checksums, target))
		throw new Error(`No PostgreSQL archive for ${target}`);
	const name = `postgresql-${release}-${target}.tar.gz`;
	const path = join(cache, name);
	const cached = existsSync(path);
	let bytes;
	if (cached) {
		bytes = readFileSync(path);
	} else {
		const response = await fetch(
			`https://github.com/theseus-rs/postgresql-binaries/releases/download/${release}/${name}`,
		);
		if (!response.ok) throw new Error(`${name}: HTTP ${response.status}`);
		bytes = await response.bytes();
	}
	if (createHash("sha256").update(bytes).digest("hex") !== checksums[target]) {
		if (cached) rmSync(path);
		throw new Error(`Wrong SHA-256 for ${path}`);
	}
	if (!cached) writeFileSync(path, bytes);
	return bytes;
}

// postgres, initdb, pg_ctl and the tools that backup, restore and pg_upgrade use.
const programs = [
	"postgres",
	"initdb",
	"pg_ctl",
	"pg_dump",
	"psql",
	"pg_upgrade",
	"pg_controldata",
	"pg_resetwal",
	"pg_dumpall",
	"pg_restore",
	"vacuumdb",
];

// Runtime dependencies of those programs in these archives. Leave out the SDK, Python,
// LLVM and optional extensions. The C++ runtime on Ubuntu 22.04 goes with its own glibc.
const mac = [
	"libpq.5",
	"libssl.3",
	"libcrypto.3",
	"libreadline.8",
	"libxml2.16",
	"liblz4.1",
	"libzstd.1",
	"libicudata.79",
	"libicui18n.79",
	"libicuuc.79",
].map((name) => `lib/${name}.dylib`);
const linux = [
	"libpq.so.5",
	"libssl.so.3",
	"libcrypto.so.3",
	"libreadline.so.8",
	"libxml2.so.2",
	"liblz4.so.1",
	"libzstd.so.1",
	"libicudata.so.72",
	"libicui18n.so.72",
	"libicuuc.so.72",
	"libcom_err.so.2",
	"libgssapi_krb5.so.2",
	"libk5crypto.so.3",
	"libkeyutils.so.1",
	"libkrb5.so.3",
	"libkrb5support.so.0",
	"liblzma.so.5",
	"libtinfo.so.6",
	"libz.so.1",
].map((name) => `lib/${name}`);
const windows = [
	"libpq",
	"libssl-3-x64",
	"libcrypto-3-x64",
	"iconv-2",
	"libxml2",
	"lz4",
	"zstd",
	"z",
	"icudt79",
	"icuin79",
	"icuuc79",
].map((name) => `bin/${name}.dll`);

// Windows itself does not include these. Use the redistributable DLLs from the build
// tools that compiled Desktop, alongside postgres.exe, with Microsoft's signature intact.
export const microsoftDlls = [
	"msvcp140.dll",
	"vcruntime140.dll",
	"vcruntime140_1.dll",
];
function microsoftRuntime() {
	const vswhere = join(
		process.env["ProgramFiles(x86)"],
		"Microsoft Visual Studio",
		"Installer",
		"vswhere.exe",
	);
	const installation = execFileSync(
		vswhere,
		[
			"-latest",
			"-products",
			"*",
			"-requires",
			"Microsoft.VisualStudio.Component.VC.Tools.x86.x64",
			"-property",
			"installationPath",
			"-utf8",
		],
		{ encoding: "utf8" },
	).trim();
	if (!installation)
		throw new Error("Cannot find Visual Studio C++ build tools");
	const redist = join(installation, "VC", "Redist", "MSVC");
	const crt = globSync("*/x64/Microsoft.VC*.CRT", { cwd: redist })
		.sort((a, b) => a.localeCompare(b, "en", { numeric: true }))
		.at(-1);
	if (!crt) throw new Error("Cannot find the Visual C++ redistributable DLLs");
	return join(redist, crt);
}

// Tauri copies the file modes to its target directory. The next build must be able to
// overwrite even the read-only licence files shipped by some of PostgreSQL's dependencies.
export function stageNotices(source, destination) {
	cpSync(source, destination, { recursive: true, dereference: true });
	for (const file of readdirSync(destination, {
		recursive: true,
		withFileTypes: true,
	}))
		if (file.isFile()) chmodSync(join(file.parentPath, file.name), 0o644);
}

export async function preparePostgres(
	target,
	build = join(import.meta.dirname, "../src-tauri/target"),
) {
	const cache = join(build, "archives");
	mkdirSync(cache, { recursive: true });
	const bytes = await archive(target, cache);
	const temporary = mkdtempSync(join(build, "postgres-"));
	try {
		const source = join(temporary, "source");
		mkdirSync(source);
		execFileSync("tar", ["-xzf", "-", "--strip-components=1"], {
			cwd: source,
			input: bytes,
		});
		const ready = join(temporary, "ready");
		const win = target.includes("windows");
		const libs = win ? windows : target.includes("apple") ? mac : linux;
		const modules = readdirSync(join(source, "lib")).filter((name) =>
			/^(plpgsql|dict_snowball|pgoutput|\w+_and_\w+)\.(dll|dylib|so)$/.test(
				name,
			),
		);
		for (const file of [
			"COPYRIGHT",
			"LICENSE",
			"share",
			...programs.map((program) => `bin/${program}${win ? ".exe" : ""}`),
			...modules.map((name) => `lib/${name}`),
			...libs,
		]) {
			// libpq.so.5, for example, is a link to a file with the minor version in its name.
			cpSync(join(source, file), join(ready, file), {
				recursive: true,
				dereference: true,
			});
		}
		stageNotices(
			join(source, "dependency-notices"),
			join(ready, "dependency-notices"),
		);
		if (win) {
			const runtime = microsoftRuntime();
			for (const name of microsoftDlls)
				cpSync(join(runtime, name), join(ready, "bin", name));
		}
		const resources = join(build, "bundle-resources");
		mkdirSync(resources, { recursive: true });
		const destination = join(resources, "postgresql");
		rmSync(destination, { recursive: true, force: true });
		renameSync(ready, destination);
	} finally {
		rmSync(temporary, { recursive: true, force: true });
	}
}

if (import.meta.url === pathToFileURL(process.argv[1] ?? "").href) {
	const target =
		process.argv[2] ??
		process.env.TAURI_ENV_TARGET_TRIPLE ??
		execFileSync("rustc", ["-vV"], { encoding: "utf8" }).match(
			/^host: (.+)$/m,
		)?.[1];
	await preparePostgres(target);
}
