import assert from "node:assert/strict";
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import test from "node:test";
import { licensesOf } from "./licenses.mjs";

function withPackages(files, look) {
	const place = mkdtempSync(join(tmpdir(), "bittery-licenses-"));
	try {
		const packages = Object.entries(files).map(([name, texts]) => {
			const directory = join(place, name);
			mkdirSync(directory);
			for (const [file, text] of Object.entries(texts))
				writeFileSync(join(directory, file), text);
			const from = `https://example.com/${name}`;
			return { name, version: "1.0.0", license: "MIT", from, directory };
		});
		look(packages);
	} finally {
		rmSync(place, { recursive: true, force: true });
	}
}

test("every package is named above its own licence, and the same text comes once", () => {
	withPackages(
		{
			one: { "LICENSE-MIT": "Copyright Lena", "index.js": "no licence" },
			two: { "license.md": "Copyright Lena\n", NOTICE: "Made by Tom" },
			three: { "README.md": "nothing" },
		},
		(packages) => {
			const parts = licensesOf(packages);
			assert.equal(parts.length, 3);
			const all = parts.join("");
			assert.match(
				all,
				/one 1\.0\.0 \(MIT\)\ntwo 1\.0\.0 \(MIT\)\n\nCopyright L/,
			);
			assert.match(all, /two 1\.0\.0 \(MIT\)\n\nMade by Tom/);
			assert.match(
				all,
				/three.*\n\nCopyright of its authors.*example\.com\/three.*\n\nPermission is hereby/,
			);
			assert.doesNotMatch(all, /no licence|nothing/);
		},
	);
});

test("a package that does not say what its licence is ends the build", () => {
	withPackages({ secretive: {} }, ([it]) => {
		assert.throws(() => licensesOf([{ ...it, license: null }]), /secretive/);
	});
});
