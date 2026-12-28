import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { readdirSync, readFileSync } from "node:fs";
import test from "node:test";

test("prepare release passes the release type directly to the pnpm script", () => {
	const workflow = readFileSync(
		new URL("../.github/workflows/prepare-release.yml", import.meta.url),
		"utf8",
	);

	assert.match(workflow, /pnpm run version:next "\$RELEASE_TYPE"/);
	assert.match(workflow, /gh workflow run ci\.yml --ref "\$branch"/);
});

/** The text of one job, so that nothing is found in the one after it. */
function job(workflow, name) {
	const text = read(`../.github/workflows/${workflow}.yml`);
	const [, body] = text.split(new RegExp(`^  ${name}:$`, "m"));
	assert.ok(body, `${workflow}.yml has the job ${name}`);
	return body.split(/^ {2}[\w-]+:$/m)[0];
}

test("the browser tests run for releases, every week and by hand, and a red one is red", () => {
	const isAsked =
		"github.event_name == 'schedule' || github.event_name == 'workflow_dispatch' || (github.event_name == 'pull_request' && startsWith(github.head_ref, 'release/v'))";
	const inOneLine = (text) => text.replaceAll(/\s+/g, " ");
	assert.ok(inOneLine(job("ci", "e2e")).includes(`if: >- ${isAsked} needs:`));
	assert.match(job("ci", "e2e"), /uses: \.\/\.github\/workflows\/e2e\.yml\n/);
	const result = inOneLine(job("ci", "web-e2e"));
	assert.ok(result.includes(`E2E_REQUIRED: >- \${{ ${isAsked} }} run:`));
	assert.ok(result.includes("needs.e2e.result"));
	// One that is skipped would count as green.
	for (const suite of ["web-e2e-run", "extension-e2e-run"])
		assert.doesNotMatch(job("e2e", suite), /^ {4}if:/m, suite);
});

test("the parts of the browser tests are all of them", () => {
	const web = job("e2e", "web-e2e-run");
	const [, parts] = /^ {8}shard: \[(.+)\]$/m.exec(web);
	const numbers = parts.split(", ").map(Number);
	assert.deepEqual(
		numbers,
		numbers.map((_, index) => index + 1),
	);
	// Then the number of jobs is the number of parts.
	assert.match(
		web,
		/--shard=\$\{\{ matrix\.shard \}\}\/\$\{\{ strategy\.job-total \}\} /,
	);
	const extension = job("e2e", "extension-e2e-run");
	assert.match(extension, /pnpm --filter extension run test:e2e:desktop/);
	assert.match(extension, /libwebkit2gtk/);
	assert.doesNotMatch(extension, /uses: .*actions\/wasm/);
});

test("main builds the Android app as people get it, because no release does", () => {
	const android = job("ci", "android");
	assert.match(android, /^ {8}part: \[tests, release\]$/m);
	assert.match(
		android,
		/\$\{\{ env\.IS_MAIN != 'true' && '-Pquick' \|\| '' \}\} :app:assembleRelease$/m,
	);
	assert.equal(android.match(/-Pquick/g).length, 1);
	assert.doesNotMatch(read("../.github/workflows/release.yml"), /gradlew/);
});

test("only main fills the large caches, so that they do not push each other out", () => {
	const actions = [
		...readdirSync(workflows).map((name) => `workflows/${name}`),
		"actions/wasm/action.yml",
	];
	for (const name of actions) {
		const [, ...caches] = read(`../.github/${name}`).split(
			"uses: Swatinem/rust-cache@",
		);
		for (const cache of caches)
			assert.match(
				cache.split(/^\s*- /m)[0],
				/save-if: (false|\$\{\{ (env\.IS_MAIN|github\.ref == 'refs\/heads\/main') \}\})\n/,
				name,
			);
	}
	const [, ...saved] = job("ci", "ios").split("uses: actions/cache/save@");
	assert.equal(saved.length, 1);
	assert.match(
		job("ci", "ios"),
		/- if: env\.IS_MAIN == 'true' && [^\n]+\n\s+uses: actions\/cache\/save@/,
	);
	assert.match(
		read("../.github/workflows/ci.yml"),
		/^ {2}IS_MAIN: \$\{\{ github\.ref == 'refs\/heads\/main' \}\}$/m,
	);
});

test("every workflow finds the Rust caches that ci.yml fills", () => {
	// rust-cache takes each variable with such a name into the key.
	const isInTheKey = /^ {2}(CARGO|CC|CFLAGS|CXX|CMAKE|RUST)\w*:/m;
	for (const name of ["ci", "e2e"]) {
		const [, env] = /^env:\n((?: {2}.*\n)+)/m.exec(
			read(`../.github/workflows/${name}.yml`),
		);
		assert.doesNotMatch(env, isInTheKey, name);
	}
});

test("whatever is part of Core builds the apps and the WASM again", () => {
	const places = {
		"the key of the WASM": read("../.github/actions/wasm/action.yml"),
		"the key of Core for iOS": /ios-core-[^}]+/.exec(job("ci", "ios"))[0],
		"the changes for iOS": job("ci", "ios-changes"),
		"the changes for Android": job("ci", "android-changes"),
	};
	for (const [place, text] of Object.entries(places))
		for (const part of [
			"packages/client-runtime",
			"packages/crypto/core",
			"packages/crypto/kdf-policy.json",
			"rust-toolchain.toml",
			".cargo",
		])
			assert.ok(text.includes(part), `${place}: ${part}`);
	// Not before the tests, or a Core that the app does not work with would stay there.
	const ios = job("ci", "ios");
	assert.ok(
		ios.indexOf("xcodebuild test") < ios.indexOf("actions/cache/save@"),
	);
});

test("a release builds WASM once and keeps the recipient page outside the Desktop window", () => {
	const release = read("../.github/workflows/release.yml");
	assert.equal(release.match(/build:crypto-wasm|build-wasm\.sh/g).length, 1);
	assert.match(job("release", "build-wasm"), /pnpm run build:crypto-wasm/);
	const desktop = job("release", "build-desktop");
	assert.match(desktop, /needs: build-wasm/);
	assert.match(desktop, /name: wasm\s+path: packages\/crypto\/wasm\/generated/);
	const { build } = JSON.parse(
		read("../apps/desktop/src-tauri/tauri.conf.json"),
	);
	assert.equal(build.frontendDist, "../dist");
	assert.match(build.beforeBuildCommand, /pnpm build:recipient/);
	const { scripts, dependencies } = JSON.parse(
		read("../apps/desktop/package.json"),
	);
	assert.match(
		scripts["build:recipient"],
		/--filter web build:recipient --outDir \.\.\/desktop\/src-tauri\/target\/bundle-resources\/recipient/,
	);
	assert.ok(!("@bittery/crypto-wasm" in dependencies));
});

test("nothing is tagged before CI is green, and nothing is published before everything is built", () => {
	const tag = job("tag-release", "tag");
	const looks = tag.indexOf("gh run list --workflow ci.yml");
	assert.ok(-1 < looks && looks < tag.indexOf("git push origin"));
	assert.match(
		job("release", "assemble"),
		/needs:\n\s+- build-desktop\n\s+- build-extension\n/,
	);
	assert.match(
		job("release", "publish-images"),
		/needs:\n\s+- build-container\n\s+- assemble\n\s+if: startsWith\(github\.ref, 'refs\/tags\/v'\)/,
	);
	assert.match(job("release", "build-container"), /needs: build-images\n/);
	assert.match(
		job("release", "publish-release"),
		/if: startsWith\(github\.ref, 'refs\/tags\/v'\)\n\s+needs:\n\s+- assemble\n\s+- publish-images\n/,
	);
});

test("a release is unsigned only if nothing is there to sign with, and stops at a half", () => {
	for (const system of ["macOS", "Windows"]) {
		const [, step] = job("release", "build-desktop").split(
			`- name: Prepare signing for ${system}\n`,
		);
		const [, env, script] =
			/^ {8}env:\n([\s\S]*?)^ {8}run: \|\n([\s\S]*?^ {10}: "\$\{.*\n)/m.exec(
				step,
			);
		const names = [...env.matchAll(/^ {10}(\w+):/gm)].map(([, name]) => name);
		assert.ok(names.length >= 5, system);
		const decide = (given) => {
			const values = names.map((name) => [name, given(name) ? "x" : ""]);
			const { status, stdout } = spawnSync("bash", ["-c", script], {
				env: { PATH: process.env.PATH, ...Object.fromEntries(values) },
				encoding: "utf8",
			});
			return [status === 0, stdout.includes("not signed")];
		};
		assert.deepEqual(
			decide(() => false),
			[true, true],
			system,
		);
		assert.deepEqual(
			decide(() => true),
			[true, false],
			system,
		);
		for (const one of names) {
			const [stops, says] = [[false, false], `${system}, ${one}`];
			assert.deepEqual(
				decide((name) => name !== one),
				stops,
				`${says} missing`,
			);
			assert.deepEqual(
				decide((name) => name === one),
				stops,
				`${says} alone`,
			);
		}
	}
});

test("a release has every file that the website links to", () => {
	const [, linked] = /RELEASE_ASSETS = \{([^}]+)\}/.exec(
		read("../packages/shared/src/releases.ts"),
	);
	const assemble = job("release", "assemble");
	for (const [, file] of linked.matchAll(/"([^"]+)"/g))
		assert.ok(assemble.includes(` ${file} `), file);
});

test("a release takes nothing out of a cache, and each job says what it may do", () => {
	const release = read("../.github/workflows/release.yml");
	assert.doesNotMatch(
		release,
		/rust-cache|cache-from|sccache|cache: pnpm|actions\/(cache|wasm)/,
	);
	assert.match(release, /^permissions:\n {2}contents: read$/m);
});

const workflows = new URL("../.github/workflows/", import.meta.url);
const read = (path) => readFileSync(new URL(path, import.meta.url), "utf8");

test("every action is pinned to a commit and says which version that is", () => {
	for (const name of [
		...readdirSync(workflows),
		"../actions/wasm/action.yml",
	]) {
		const uses = read(`../.github/workflows/${name}`).matchAll(
			/^\s*(?:- )?uses: (.+)$/gm,
		);
		for (const [, action] of uses)
			assert.match(
				action,
				/^(\.\/\.github\/\S+|\S+@[0-9a-f]{40} # v\S+|docker:\/\/\S+@sha256:[0-9a-f]{64})$/,
				name,
			);
	}
});

test("a prepared release takes every file along that carries the version", () => {
	const workflow = read("../.github/workflows/prepare-release.yml");
	const files = read("./sync-version.mjs").matchAll(/"((?:apps\/)[^"]+)"/g);
	for (const [, file] of files)
		assert.ok(workflow.split("git add")[1].includes(file), file);
});

test("an image is built from the lockfiles alone, for both kinds of processors", () => {
	for (const path of ["apps/server/Dockerfile", "apps/web/Dockerfile"]) {
		const dockerfile = read(`../${path}`);
		assert.match(dockerfile, /cargo build .*--locked|CI=true .*build-wasm\.sh/);
	}
	assert.match(read("../apps/server/Dockerfile"), /Cargo\.lock/);
	// The one of the Runtime comes with its folder.
	assert.match(
		read("../apps/web/Dockerfile"),
		/COPY packages\/client-runtime packages\/client-runtime/,
	);
	for (const name of ["ci", "release"])
		assert.match(
			read(`../.github/workflows/${name}.yml`),
			/runner: \[ubuntu-latest, ubuntu-24\.04-arm\]/,
		);
});
