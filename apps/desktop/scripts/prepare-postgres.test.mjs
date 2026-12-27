import assert from "node:assert/strict";
import {
	chmodSync,
	mkdirSync,
	mkdtempSync,
	readFileSync,
	rmSync,
	statSync,
	writeFileSync,
} from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import test from "node:test";
import { preparePostgres, stageNotices } from "./prepare-postgres.mjs";
import { programsToSign } from "./signing.mjs";

function scratch(t) {
	const dir = mkdtempSync(join(tmpdir(), "Desktop build "));
	t.after(() => rmSync(dir, { recursive: true, force: true }));
	return dir;
}

test("a second Tauri build can overwrite read-only notices from the archive", (t) => {
	const root = scratch(t);
	const source = join(root, "source");
	const staged = join(root, "staged");
	mkdirSync(join(source, "dependency"), { recursive: true });
	const file = join("dependency", "LICENSE");
	writeFileSync(join(source, file), "licence");
	chmodSync(join(source, file), 0o444);
	stageNotices(source, staged);
	assert.ok(statSync(join(staged, file)).mode & 0o200);
	assert.equal(readFileSync(join(staged, file), "utf8"), "licence");
});

test("the download must match the pin before it is extracted or replaces a working build", async (t) => {
	const build = scratch(t);
	const old = join(build, "bundle-resources", "postgresql");
	mkdirSync(old, { recursive: true });
	writeFileSync(join(old, "COPYRIGHT"), "old");
	const request = t.mock.method(
		globalThis,
		"fetch",
		async () => new Response("wrong bytes"),
	);
	for (const target of [
		"aarch64-apple-darwin",
		"x86_64-pc-windows-msvc",
		"x86_64-unknown-linux-gnu",
	]) {
		await assert.rejects(preparePostgres(target, build), /Wrong SHA-256/);
		const url = request.mock.calls.at(-1).arguments[0];
		assert.ok(url.endsWith(`-${target}.tar.gz`));
		// A second build rechecks even a local archive.
		writeFileSync(join(build, "archives", url.split("/").at(-1)), "changed");
		await assert.rejects(preparePostgres(target, build), /Wrong SHA-256/);
	}
	await assert.rejects(preparePostgres("unknown", build), /No PostgreSQL/);
	assert.equal(request.mock.callCount(), 3);
	assert.equal(readFileSync(join(old, "COPYRIGHT"), "utf8"), "old");
});

test("the signing step covers PostgreSQL and its libraries, keeping the runtime from Microsoft signed", (t) => {
	for (const [target, exe, library] of [
		["aarch64-apple-darwin", "", "plpgsql.dylib"],
		["x86_64-pc-windows-msvc", ".exe", "plpgsql.dll"],
	]) {
		const resources = scratch(t);
		const postgres = join(resources, "postgresql");
		const tool = join(postgres, "bin", `postgres${exe}`);
		const module = join(postgres, "lib", library);
		const previous = join(postgres, "previous", "bin", `postgres${exe}`);
		for (const dir of ["bin", "lib", "previous/bin", "previous/lib"])
			mkdirSync(join(postgres, dir), { recursive: true });
		for (const file of [
			tool,
			module,
			previous,
			join(postgres, "LICENSE"),
			join(postgres, "bin", "vcruntime140.dll"),
		])
			writeFileSync(file, "");
		assert.deepEqual(programsToSign(target, resources), [
			join(resources, `bittery-native-host${exe}`),
			tool,
			module,
			previous,
		]);
	}
});
