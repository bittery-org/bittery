import { execFileSync } from "node:child_process";
import { readdirSync, readFileSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { pathToFileURL } from "node:url";

// The licence of Bittery and those of everything that is built into one of its programs, as one text. It goes
// along with each of them, because MIT, BSD, Apache and the GPL ask for that. What is in a program comes from
// the lockfiles, so there is no list to keep.
//
//     node scripts/licenses.mjs server|wasm|web|extension|desktop [TARGET OF RUST]

const FONTS = [
	["Inter", "packages/ui/src/fonts/Inter-OFL.txt"],
	["Geist Mono", "packages/ui/src/fonts/GeistMono-OFL.txt"],
];
const GPL = ["Bittery", "LICENSE-GPL"];
/** build-wasm.sh makes it, because where the web app is built there is no Rust. */
const WASM = [
	"What is in the WebAssembly module",
	"packages/crypto/wasm/generated/wasm-bindgen/licenses.txt",
];
/** Lies in our code and in no lockfile. */
const WEBSITES = {
	name: "Public Suffix List",
	version: "",
	license: "MPL-2.0",
	from: "https://publicsuffix.org",
	directory: "packages/client-runtime/crates/bittery-client-core/src/websites",
};
const PROGRAMS = {
	server: { texts: [["Bittery", "LICENSE"]], cargo: "apps/server" },
	wasm: {
		texts: [],
		cargo: "packages/client-runtime/crates/bittery-client-bindings",
		also: [WEBSITES],
	},
	web: { texts: [GPL, ...FONTS, WASM], npm: "web" },
	extension: { texts: [GPL, ...FONTS, WASM], npm: "extension" },
	desktop: {
		texts: [GPL, ["Bittery Server", "apps/server/LICENSE"], ...FONTS],
		cargo: "apps/desktop/src-tauri",
		npm: "desktop",
		also: [WEBSITES],
	},
};
const root = join(import.meta.dirname, "..");

const IS_LICENSE = /^(licen[cs]e|copying|copyright|notice|unlicense)/i;
/** The terms of the MIT licence, for authors who only name it. */
const MIT = `Permission is hereby granted, free of charge, to any person obtaining a copy of this software and associated
documentation files (the "Software"), to deal in the Software without restriction, including without limitation the
rights to use, copy, modify, merge, publish, distribute, sublicense, and/or sell copies of the Software, and to
permit persons to whom the Software is furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all copies or substantial portions of the
Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED TO THE
WARRANTIES OF MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE AUTHORS OR
COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR
OTHERWISE, ARISING FROM, OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE SOFTWARE.`;
const run = (command, args) =>
	JSON.parse(
		execFileSync(command, args, {
			cwd: root,
			encoding: "utf8",
			maxBuffer: 2 ** 30,
			// On Windows pnpm is a script, which only a shell can start.
			shell: command === "pnpm" && process.platform === "win32",
		}),
	);

/** The crates that are compiled into the program itself for this target. */
function cratesOf(folder, target) {
	const metadata = run("cargo", [
		...["metadata", "--locked", "--format-version", "1"],
		...["--filter-platform", target, "--manifest-path", `${folder}/Cargo.toml`],
	]);
	const nodes = new Map(metadata.resolve.nodes.map((node) => [node.id, node]));
	const used = new Set();
	const visit = (id) => {
		if (used.has(id)) return;
		used.add(id);
		for (const { pkg, dep_kinds } of nodes.get(id).deps)
			if (dep_kinds.some(({ kind }) => kind === null)) visit(pkg);
	};
	visit(metadata.resolve.root);
	return metadata.packages
		.filter(({ id, name }) => used.has(id) && !/^bittery\b/i.test(name))
		.map(({ name, version, license, repository, manifest_path }) => ({
			...{ name, version, license, from: repository },
			directory: dirname(manifest_path),
		}));
}

/** Those of our own packages count as well, hence the dots. */
function npmPackagesOf(app) {
	const byLicense = run("pnpm", [
		...["--filter", `${app}...`, "licenses", "list", "--prod", "--json"],
	]);
	return Object.values(byLicense)
		.flat()
		.flatMap(({ name, versions, license, homepage, paths }) =>
			paths.map((directory, index) => ({
				...{ name, version: versions[index], license, from: homepage },
				directory,
			})),
		);
}

const textsIn = (directory) =>
	readdirSync(resolve(root, directory), { withFileTypes: true })
		.filter((entry) => entry.isFile() && IS_LICENSE.test(entry.name))
		.map(({ name }) =>
			readFileSync(resolve(root, directory, name), "utf8").trim(),
		);

/**
 * Each text once, below the names of all that come with it. A package without one often has a sibling from
 * the same repository that brings it along.
 */
export function licensesOf(packages) {
	const all = packages.map((it) => ({ ...it, texts: textsIn(it.directory) }));
	const namesByText = new Map();
	for (const { name, version, license, from, texts } of all) {
		const sibling = all.find((it) => it.from === from && it.texts.length > 0);
		const own = texts.length > 0 ? texts : (sibling?.texts ?? []);
		if (own.length === 0) {
			if (!license || license === "Unknown")
				throw new Error(`${name} ${version} does not say what its licence is`);
			const terms = /\bMIT\b/.test(license) ? `\n\n${MIT}` : "";
			own.push(
				`Copyright of its authors, ${from}. Its licence is ${license}.${terms}`,
			);
		}
		for (const text of own) {
			const names = namesByText.get(text) ?? new Set();
			namesByText.set(text, names.add(`${name} ${version} (${license})`));
		}
	}
	return [...namesByText]
		.map(([text, names]) => `${[...names].sort().join("\n")}\n\n${text}\n`)
		.sort();
}

if (import.meta.url === pathToFileURL(process.argv[1] ?? "").href) {
	const [name, target] = process.argv.slice(2);
	const { texts, cargo, npm, also = [] } = PROGRAMS[name];
	const parts = [
		...texts.map(
			([title, file]) =>
				`${title}\n\n${readFileSync(join(root, file), "utf8").trim()}\n`,
		),
		...licensesOf([
			...also,
			...(cargo ? cratesOf(cargo, target) : []),
			...(npm ? npmPackagesOf(npm) : []),
		]),
	];
	process.stdout.write(parts.join(`\n${"=".repeat(80)}\n\n`));
}
