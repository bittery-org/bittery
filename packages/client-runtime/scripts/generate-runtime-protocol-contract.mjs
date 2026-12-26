import { execFile } from "node:child_process";
import { mkdir, readFile, writeFile } from "node:fs/promises";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { promisify } from "node:util";
import { compile } from "json-schema-to-typescript";
import { androidSurface, kotlinProtocol } from "./kotlin-protocol.mjs";
import { withAnswers, withoutMobile } from "./mobile-protocol.mjs";
import { iosSurface, swiftProtocol } from "./swift-protocol.mjs";

const run = promisify(execFile);
const packageRoot = path.resolve(
	path.dirname(fileURLToPath(import.meta.url)),
	"..",
);
const outputRoot = path.join(packageRoot, "generated/runtime-protocol");
const schemaPath = path.join(outputRoot, "contract.schema.json");
const typesPath = path.join(outputRoot, "contract.ts");
const kotlinPath = path.join(outputRoot, "kotlin/Protocol.kt");
const swiftPath = path.join(outputRoot, "swift/Protocol.swift");
const check = process.argv.includes("--check");
const schemaId = "urn:bittery:client-runtime:runtime-protocol";

const { stdout } = await run(
	"cargo",
	[
		"run",
		"--quiet",
		"--manifest-path",
		path.join(packageRoot, "Cargo.toml"),
		"--features",
		"generators",
		"--bin",
		"generate-runtime-protocol-contract-schema",
	],
	{ cwd: packageRoot },
);
const whole = JSON.parse(stdout);
const schema = withoutMobile(whole);
schema.$id = schemaId;
const schemaText = `${JSON.stringify(schema, null, 2)}\n`;
const typesText = (
	await compile(schema, "RuntimeProtocolContract", {
		additionalProperties: false,
		bannerComment:
			"/* eslint-disable */\n/* This file is generated. Do not edit. */",
		format: false,
		unknownAny: false,
	})
).replace(/[ \t]+$/gm, "");

const outputs = [
	[schemaPath, schemaText],
	[typesPath, typesText],
	[kotlinPath, kotlinProtocol(whole, withAnswers(androidSurface))],
	[swiftPath, swiftProtocol(whole, withAnswers(iosSurface))],
];
if (check) {
	const stale = [];
	for (const [file, expected] of outputs) {
		const actual = await readFile(file, "utf8").catch(() => "");
		if (actual !== expected) stale.push(path.relative(packageRoot, file));
	}
	if (stale.length > 0) {
		throw new Error(
			`Generated Runtime protocol contract is stale: ${stale.join(", ")}`,
		);
	}
} else {
	await Promise.all(
		[kotlinPath, swiftPath].map((file) =>
			mkdir(path.dirname(file), { recursive: true }),
		),
	);
	await Promise.all(
		outputs.map(([file, contents]) => writeFile(file, contents)),
	);
}
