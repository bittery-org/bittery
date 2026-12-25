import assert from "node:assert/strict";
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

test("web E2E runs for releases and scheduled or manual verification", () => {
	const workflow = readFileSync(
		new URL("../.github/workflows/ci.yml", import.meta.url),
		"utf8",
	);

	assert.match(
		workflow,
		/web-e2e-run:\n(?:.|\n)*?if: >-\n\s+github\.event_name == 'schedule' \|\|\n\s+github\.event_name == 'workflow_dispatch' \|\|\n\s+\(github\.event_name == 'pull_request' && startsWith\(github\.head_ref, 'release\/v'\)\)/,
	);
	assert.match(
		workflow,
		/E2E_REQUIRED: >-\n\s+\$\{\{ github\.event_name == 'schedule' \|\|\n\s+github\.event_name == 'workflow_dispatch' \|\|\n\s+\(github\.event_name == 'pull_request' && startsWith\(github\.head_ref, 'release\/v'\)\) \}\}/,
	);
});

const workflows = new URL("../.github/workflows/", import.meta.url);
const read = (path) => readFileSync(new URL(path, import.meta.url), "utf8");

test("every action is pinned to a commit and says which version that is", () => {
	for (const name of readdirSync(workflows)) {
		const uses = read(`../.github/workflows/${name}`).matchAll(
			/^\s*(?:- )?uses: (.+)$/gm,
		);
		for (const [, action] of uses)
			assert.match(
				action,
				/^(\S+@[0-9a-f]{40} # v\S+|docker:\/\/\S+@sha256:[0-9a-f]{64})$/,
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
