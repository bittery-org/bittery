import { readdirSync, readFileSync } from "node:fs";
import { join, relative, resolve } from "node:path";

// Keeps the self-hosting docs and the server's environment variables in sync,
// in both directions:
//
//  1. Every variable documented in the self-hosting docs is actually read by
//     `apps/server/src`, so the docs cannot advertise a knob that does nothing.
//
//  2. Every variable the server reads is documented, so a new knob cannot ship
//     to .env.example and docker-compose.yml while the docs never learn about
//     it.
//
//  3. An installation with Docker Compose hands every documented variable to the
//     server, and it, its .env.example and the template for Railway name none
//     that nobody reads.
//
//  4. A default in the docs is the one that somebody gets who sets nothing: the
//     one of the Compose file, or else the one in the server.
//
// Both allow-lists below are explicit and carry a reason per entry, and a stale
// entry is an error - the check must never quietly stop covering something.
//
// Usage: node scripts/check-env-docs.mjs

const SERVER_SRC = "apps/server/src";
const DOCS_DIR = "apps/marketing/src/content";
const LANGUAGES = ["en", "de"];
const ENV_EXAMPLE = ".env.example";
const SERVER_CONFIG = "apps/server/src/config/mod.rs";
const COMPOSE_FILE = "deploy/docker/docker-compose.yml";
const COMPOSE_ENV_EXAMPLE = "deploy/docker/.env.example";
const RAILWAY_TEMPLATE = "deploy/railway/template.json";

// Documented, but deliberately not read by the Rust server.
const DOCS_ONLY_VARS = new Map([
	[
		"BITTERY_RELEASE",
		"consumed by Compose to pin the coordinated server and web image pair",
	],
	["RELEASE", "only a variable of the shell in the manual setup"],
	["DOMAIN", "consumed by Caddy and Compose for TLS; never reaches the server"],
	["COMPOSE_PROFILES", "a docker compose flag, not an application variable"],
	[
		"DB_PASSWORD",
		"interpolated into DATABASE_URL by Compose; the server only sees DATABASE_URL",
	],
]);

// Read by the server, but deliberately absent from the self-hosting docs.
const UNDOCUMENTED_SERVER_VARS = new Map([
	[
		"BITTERY_DATA_DIR",
		"set by the image that brings everything along; people choose the place with a volume",
	],
	[
		"BITTERY_WEB_DIR",
		"set by the image that brings everything along, where its web app is",
	],
	[
		"BITTERY_DEV_MAIL_OUTBOX",
		"local-development file the dev auth stubs append emailed verification codes to; must not be advertised as a deployment option",
	],
	[
		"BITTERY_ENABLE_DEV_AUTH_STUBS",
		"local-development stub for auth email delivery; must not be advertised as a deployment option",
	],
	[
		"HOST",
		"bind address; the shipped images always run on the 0.0.0.0 default",
	],
	[
		"PORT",
		"set by the image; Caddy and the health checks expect the server there",
	],
	[
		"NODE_ENV",
		"production detection inherited from the Node-era server; set by the images, not by operators",
	],
]);

// Matches the accessors the server reads environment variables through:
// `std::env::var("X")`, `env::var_os("X")`, and the `env_*` helpers
// (`env_i64`, `env_flag`, ...). A new accessor must either follow that naming
// or be added here, otherwise its variable is invisible to check 2. Command::env_remove
// keeps a variable out of a child process and never reads it.
const ENV_ACCESSOR =
	/\benv(?:::var(?:_os)?|_(?!remove\b)[a-z0-9_]+)\s*\(\s*"([A-Z][A-Z0-9_]*)"/g;

// Some variables are reached indirectly, so the name and the `env::var` call sit
// in different places. Any env-var-shaped literal in the server that
// .env.example also lists counts as a read: that pair is not a coincidence, and
// .env.example is one of the two places the undocumented variables were hiding.
const ENV_SHAPED_LITERAL = /"([A-Z][A-Z0-9]*(?:_[A-Z0-9]+)+)"/g;
const CONFIG_ENV_LITERAL = /"([A-Z][A-Z0-9_]*)"/g;

// `| \`NAME\` | default | description |` table rows, and `NAME=value` lines in
// shell snippets (including Compose-style `- NAME=value`).
const DOC_TABLE_ROW = /^\|\s*`([A-Z][A-Z0-9_]*)`/gm;
const DOC_ASSIGNMENT = /^\s*(?:[-#]\s*)?([A-Z][A-Z0-9_]*)=/gm;

function listFiles(dir, predicate) {
	return readdirSync(resolve(dir), { recursive: true, withFileTypes: true })
		.filter((entry) => entry.isFile() && predicate(entry.name))
		.map((entry) =>
			relative(process.cwd(), join(entry.parentPath, entry.name)),
		);
}

function matchAll(content, pattern) {
	return [...content.matchAll(pattern)].map((match) => match[1]);
}

// Test modules set and read variables purely to exercise the code under test;
// documenting those would be noise.
function isTestFile(fileName) {
	return (
		fileName.endsWith("_tests.rs") ||
		fileName === "tests.rs" ||
		fileName === "test_support.rs"
	);
}

const exampleVars = new Set(
	matchAll(readFileSync(resolve(ENV_EXAMPLE), "utf8"), DOC_ASSIGNMENT),
);

const serverVars = new Set();
for (const filePath of listFiles(
	SERVER_SRC,
	(name) => name.endsWith(".rs") && !isTestFile(name),
)) {
	const content = readFileSync(filePath, "utf8");
	const productionContent = content.split("\n#[cfg(test)]")[0];
	for (const name of matchAll(content, ENV_ACCESSOR)) {
		serverVars.add(name);
	}
	// Startup configuration intentionally receives an injected lookup function instead of reading
	// process-global state itself. Every env-shaped literal in its production section is therefore
	// a real configuration key, even when it is not listed in .env.example.
	if (filePath === `${SERVER_SRC}/config/mod.rs`) {
		for (const name of matchAll(productionContent, CONFIG_ENV_LITERAL)) {
			serverVars.add(name);
		}
	}
	for (const name of matchAll(content, ENV_SHAPED_LITERAL)) {
		if (exampleVars.has(name)) {
			serverVars.add(name);
		}
	}
}

const varsByLanguage = new Map(LANGUAGES.map((lang) => [lang, new Set()]));
const docFiles = [];
for (const [language, names] of varsByLanguage) {
	const dir = `${DOCS_DIR}/${language}/docs/self-hosting`;
	for (const filePath of listFiles(dir, (name) => name.endsWith(".md"))) {
		docFiles.push(filePath);
		const content = readFileSync(filePath, "utf8");
		for (const name of [
			...matchAll(content, DOC_TABLE_ROW),
			...matchAll(content, DOC_ASSIGNMENT),
		]) {
			names.add(name);
		}
	}
}
const documentedVars = new Set(
	[...varsByLanguage.values()].flatMap((names) => [...names]),
);

const errors = [];

// Both languages document the same.
for (const [language, names] of varsByLanguage) {
	for (const name of [...documentedVars].sort()) {
		if (!names.has(name)) {
			errors.push(`${name} is missing in the guides in "${language}".`);
		}
	}
}

if (serverVars.size === 0) {
	errors.push(
		`no environment variables found in ${SERVER_SRC} - the ENV_ACCESSOR pattern in this script is probably stale`,
	);
}

// 1. Documented -> read by the server.
for (const name of [...documentedVars].sort()) {
	if (serverVars.has(name) || DOCS_ONLY_VARS.has(name)) {
		continue;
	}
	errors.push(
		`${name} is documented in ${DOCS_DIR} but nothing in ${SERVER_SRC} reads it. Remove it from the docs, or add it to DOCS_ONLY_VARS in this script with a reason if it is consumed outside the server.`,
	);
}

// 2. Read by the server -> documented.
for (const name of [...serverVars].sort()) {
	if (documentedVars.has(name) || UNDOCUMENTED_SERVER_VARS.has(name)) {
		continue;
	}
	errors.push(
		`${name} is read by ${SERVER_SRC} but is documented nowhere in ${DOCS_DIR}. Document it, or add it to UNDOCUMENTED_SERVER_VARS in this script with a reason.`,
	);
}

// 3. What an installation hands over. The default of a variable is what stands behind `:-`.
const compose = readFileSync(resolve(COMPOSE_FILE), "utf8");
const composeServer = compose
	.split(/^ {2}server:$/m)[1]
	.split(/^ {4}depends_on:$/m)[0];
const composeDefaults = new Map(
	[...composeServer.matchAll(/^ {6}- ([A-Z0-9_]+)=(.*)$/gm)].map(
		([, name, value]) => [
			name,
			value.startsWith(`\${${name}:-`) ? value.slice(name.length + 4, -1) : "",
		],
	),
);
for (const name of [...documentedVars].sort()) {
	// Direct TLS requires the one container's persistent data folder. Compose terminates TLS at Caddy.
	// Only the one container has the separate recipient assets beside the Server.
	if (
		[
			"BITTERY_HTTPS_URL",
			"SHARE_LINK_URL",
			"SHARE_LINK_PORT",
			"SHARE_LINK_PROXY_IP",
		].includes(name)
	)
		continue;
	if (serverVars.has(name) && !composeDefaults.has(name)) {
		errors.push(
			`${name} is documented, but ${COMPOSE_FILE} does not hand it to the server, so it does nothing there.`,
		);
	}
}
const railwayServer = JSON.parse(
	readFileSync(resolve(RAILWAY_TEMPLATE), "utf8"),
).services.find(({ name }) => name === "Server");
for (const [file, names] of [
	[COMPOSE_FILE, composeDefaults.keys()],
	[
		RAILWAY_TEMPLATE,
		Object.keys(railwayServer.variables).filter(
			// Only for people, who copy it from there.
			(name) => name !== "BITTERY_ADDRESS",
		),
	],
]) {
	for (const name of names) {
		if (!serverVars.has(name)) {
			errors.push(
				`${file} sets ${name}, but nothing in ${SERVER_SRC} reads it.`,
			);
		}
	}
}
const composeReads = new Set(
	matchAll(compose, /(?<!\$)\$\{([A-Z][A-Z0-9_]*)/g),
);
composeReads.add("COMPOSE_PROFILES");
for (const name of new Set(
	matchAll(readFileSync(resolve(COMPOSE_ENV_EXAMPLE), "utf8"), DOC_ASSIGNMENT),
)) {
	if (!composeReads.has(name)) {
		errors.push(
			`${COMPOSE_ENV_EXAMPLE} names ${name}, but ${COMPOSE_FILE} does not read it.`,
		);
	}
}

// 4. The defaults in the docs.
const config = readFileSync(resolve(SERVER_CONFIG), "utf8");
const serverDefaults = new Map(
	[
		...config.matchAll(
			/"([A-Z][A-Z0-9_]*)",\s*(\d+|true|false|DEFAULT_[A-Z_]+),?\s*\)/g,
		),
	].map(([, name, value]) => [
		name,
		config.match(new RegExp(`const ${value}: \\w+ = (\\w+);`))?.[1] ?? value,
	]),
);
if (serverDefaults.size === 0) {
	errors.push(`no defaults found in ${SERVER_CONFIG} - the pattern is stale`);
}
for (const filePath of docFiles) {
	const content = readFileSync(filePath, "utf8");
	for (const [, name, documented] of content.matchAll(
		/^\|\s*`([A-Z][A-Z0-9_]*)`\s*\|\s*`([^`]+)`\s*\|/gm,
	)) {
		const real = composeDefaults.get(name) || serverDefaults.get(name);
		if (real && real !== documented) {
			errors.push(
				`${filePath} says that ${name} is ${documented} by default, but it is ${real}.`,
			);
		}
	}
}

// 5. Neither allow-list may rot: an entry that no longer applies has to go.
for (const [name, reason] of DOCS_ONLY_VARS) {
	if (!documentedVars.has(name)) {
		errors.push(
			`DOCS_ONLY_VARS lists ${name} ("${reason}") but it is no longer documented. Drop the entry.`,
		);
		continue;
	}
	if (serverVars.has(name)) {
		errors.push(
			`DOCS_ONLY_VARS lists ${name} ("${reason}") but ${SERVER_SRC} now reads it. Drop the entry.`,
		);
	}
}

for (const [name, reason] of UNDOCUMENTED_SERVER_VARS) {
	if (!serverVars.has(name)) {
		errors.push(
			`UNDOCUMENTED_SERVER_VARS lists ${name} ("${reason}") but ${SERVER_SRC} no longer reads it. Drop the entry.`,
		);
		continue;
	}
	if (documentedVars.has(name)) {
		errors.push(
			`UNDOCUMENTED_SERVER_VARS lists ${name} ("${reason}") but it is documented now. Drop the entry.`,
		);
	}
}

if (errors.length > 0) {
	console.error("Env var documentation check failed:\n");
	for (const error of errors) {
		console.error(`  - ${error}`);
	}
	process.exit(1);
}

console.log(
	`Env var documentation check passed (${serverVars.size} server env vars, ${documentedVars.size} documented, ${UNDOCUMENTED_SERVER_VARS.size + DOCS_ONLY_VARS.size} allow-listed).`,
);
