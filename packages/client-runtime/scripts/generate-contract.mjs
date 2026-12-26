import { execFile } from "node:child_process";
import { mkdir, readFile, writeFile } from "node:fs/promises";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { promisify } from "node:util";
import Ajv2020 from "ajv/dist/2020.js";
import { compile } from "json-schema-to-typescript";
import { generateStandaloneValidator } from "./generate-standalone-validator.mjs";

const run = promisify(execFile);
const packageRoot = path.resolve(
	path.dirname(fileURLToPath(import.meta.url)),
	"..",
);
const NOTE = "/* This file is generated. Do not edit. */";

/** The schema of a contract as Rust defines it. */
export async function schemaOf(contract) {
	const { stdout } = await run(
		"cargo",
		[
			"run",
			"--quiet",
			"--features",
			"generators",
			"--bin",
			"generate-contract-schema",
			contract,
		],
		{ cwd: packageRoot, maxBuffer: 64 * 1024 * 1024 },
	);
	return JSON.parse(stdout);
}

/**
 * Writes the schema of a contract, its types and its validators into `generated/<contract>`. With `--check` it
 * only compares. `validators` names for each function the type that it checks, for a contract that JavaScript
 * checks, and `more` further files.
 */
export async function generateContract(
	contract,
	{ schema, title, validators, formats = [], more = {} },
) {
	const id = `urn:bittery:client-runtime:${contract}`;
	schema.$id = id;
	const types = await compile(schema, title, {
		additionalProperties: false,
		bannerComment: `/* eslint-disable */\n${NOTE}`,
		format: false,
		unknownAny: false,
	});

	const files = {
		"contract.schema.json": `${JSON.stringify(schema, null, 2)}\n`,
		"contract.ts": types.replace(/[ \t]+$/gm, ""),
		...(validators && filesOfValidators(schema, validators, formats)),
		...more,
	};

	const check = process.argv.includes("--check");
	const stale = [];
	for (const [name, text] of Object.entries(files)) {
		const file = path.join(packageRoot, "generated", contract, name);
		if (!check) {
			await mkdir(path.dirname(file), { recursive: true });
			await writeFile(file, text);
		} else if ((await readFile(file, "utf8").catch(() => "")) !== text)
			stale.push(path.relative(packageRoot, file));
	}
	if (stale.length > 0)
		throw new Error(`The generated contract is stale: ${stale.join(", ")}`);
}

function filesOfValidators(schema, validators, formats) {
	const ajv = new Ajv2020({
		allErrors: false,
		code: { esm: true, source: true },
		strict: true,
	});
	for (const format of formats) ajv.addFormat(format, true);
	ajv.addSchema(schema);
	const exports = {};
	for (const [name, { slug, type }] of Object.entries(validators)) {
		exports[name] = `${schema.$id}:${slug}`;
		ajv.addSchema({
			$id: exports[name],
			$ref: `${schema.$id}#/$defs/${type}`,
		});
	}
	for (const one of Object.values(exports)) ajv.getSchema(one);

	const names = Object.values(validators).map(({ type }) => type);
	const declarations = Object.entries(validators).map(
		([name, { type }]) =>
			`export declare function ${name}(value: unknown): value is ${type};\n`,
	);
	return {
		"validator.js": `${NOTE}\n${generateStandaloneValidator(ajv, exports)}`,
		"validator.d.ts": `${NOTE}\nimport type { ${names.sort().join(", ")} } from "./contract";\n${declarations.join("")}`,
	};
}
