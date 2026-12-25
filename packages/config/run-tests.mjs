// Runs the tests of the package it is started in, each file in its own `bun test` process: a module
// mock stays for the whole process and would reach the files after it. A `.tsx` test gets a DOM before
// react-dom is loaded.
//
//     node ../../packages/config/run-tests.mjs [folder …]        without a folder: src

import { spawn } from "node:child_process";
import { globSync } from "node:fs";
import { fileURLToPath } from "node:url";

const DOM = fileURLToPath(
	new URL("../client-runtime/src/testing/jsdom-preload.ts", import.meta.url),
);
const AT_ONCE = 4;

const folders = process.argv.length > 2 ? process.argv.slice(2) : ["src"];
const files = folders
	.flatMap((folder) =>
		globSync(`${folder}/**/*.test.{js,jsx,mjs,cjs,ts,tsx,mts,cts}`),
	)
	.sort();
if (files.length === 0) {
	console.error(`No test files found under ${folders.join(" or ")}.`);
	process.exit(1);
}

function run(file) {
	const preload = /\.[jt]sx$/.test(file) ? ["--preload", DOM] : [];
	const child = spawn("bun", ["test", ...preload, file]);
	const output = [];
	child.stdout.on("data", (chunk) => output.push(chunk));
	child.stderr.on("data", (chunk) => output.push(chunk));
	return new Promise((resolve) => {
		child.on("error", (error) => resolve({ isOk: false, text: String(error) }));
		child.on("close", (code) =>
			resolve({ isOk: code === 0, text: Buffer.concat(output).toString() }),
		);
	});
}

const failed = [];
const waiting = [...files];
await Promise.all(
	Array.from({ length: AT_ONCE }, async () => {
		for (let file = waiting.shift(); file; file = waiting.shift()) {
			const { isOk, text } = await run(file);
			process.stdout.write(text);
			if (!isOk) failed.push(file);
		}
	}),
);

if (failed.length > 0) {
	console.error(`\n${failed.length} of ${files.length} test files failed:`);
	for (const file of failed) console.error(`  ${file}`);
	process.exit(1);
}
console.log(`\nAll ${files.length} test files passed.`);
