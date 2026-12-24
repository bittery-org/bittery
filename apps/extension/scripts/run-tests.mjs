// Each file has its own `bun test` process: a module mock stays for the whole process and would reach the
// files after it.

import { spawnSync } from "node:child_process";
import { globSync } from "node:fs";

const files = globSync("tests/{lib,runtime,window}/*.test.ts").sort();
if (files.length === 0) throw new Error("No test files found.");
const failed = files.filter(
	(file) => spawnSync("bun", ["test", file], { stdio: "inherit" }).status !== 0,
);
if (failed.length > 0) {
	console.error(`\nFailed:\n${failed.join("\n")}`);
	process.exit(1);
}
console.log(`\nAll ${files.length} test files passed.`);
