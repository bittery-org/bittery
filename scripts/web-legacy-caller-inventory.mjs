#!/usr/bin/env node
/**
 * Executable inventory of the Web's remaining legacy API-client callers (ticket 114).
 *
 * A caller is a production module under `apps/web/src` that either contains a legacy access
 * site itself or imports, from a workspace package, a symbol whose defining module reaches one.
 * Package symbols are resolved through re-export barrels by name, so importing
 * `useAvailableTags` from `@bittery/core/hooks` does not count as importing `useTeamAvatar`.
 * Type-only imports never count: they do not execute.
 *
 * Legacy access sites (see `SITE_RULES`):
 * - `useApiClient()`: the `ApiProvider` client, which attaches a bearer from the legacy token
 *   store. Runtime Sign-in never fills that store, so an authenticated call answers 401.
 * - A client built from a stored legacy token (`createAccountApiClient`,
 *   `createStoredAccountApiClient`, `getClientForAccount`, ...) or received as an `ApiClient`
 *   parameter, and the core services that hold one (`core.vaults.*`,
 *   `core.accounts.resolveAccounts`, `refreshActiveVaults`).
 * - `apiQueries.*` query definitions, which run on whichever client they are given.
 * - `createApiClientForServer()`: a sessionless ceremony client. It carries no Session, so its
 *   calls are public by construction.
 *
 * A caller is `public` when every site it has is sessionless or calls only an operation the
 * Server serves without a Session (`PUBLIC_OPERATIONS`); otherwise it is authenticated and must
 * have an owner in `OWNERS`. An authenticated caller absent from `OWNERS` is `unowned`.
 *
 * Limits, stated so the output is read correctly:
 * - Composition roots (`COMPOSITION_MODULES`) are not traversed. They construct services that
 *   hold legacy clients; that use is counted where a caller invokes the service
 *   (`core.vaults.*` ...), not wherever the context is imported.
 * - Modules that define the legacy client (`DEFINITION_MODULES`) are neither scanned nor
 *   traversed; their callers are.
 * - Detection is lexical. A client bound under an unusual shape (for example destructured from
 *   a helper's result) is still found through the constructor call in the same module.
 *
 * Usage: `node scripts/web-legacy-caller-inventory.mjs [--json] [--check]`.
 * `--check` exits 1 when an authenticated caller has no owner, or when an `OWNERS` entry is
 * stale (its file is no longer a caller, so the entry must be removed).
 */
import { existsSync, readdirSync, readFileSync, statSync } from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

/** Web caller → ticket that owns its move to the Client Runtime. */
export const OWNERS = new Map([
	// 107: recipient provisioning and Vault key rotation.
	["apps/web/src/hooks/use-vault-key-rotation.ts", "107"],
	["apps/web/src/lib/vault-key-rotation-adapter.ts", "107"],
	// 115: key-material ceremonies. Each dialog runs its `auth.me` (ticket 110) and
	// `vaults.list` (ticket 114) queries only while open, so a closed dialog sends nothing.
	["apps/web/src/components/settings/change-email-dialog.tsx", "115"],
	["apps/web/src/components/settings/change-password-dialog.tsx", "115"],
	[
		"apps/web/src/components/settings/regenerate-recovery-key-dialog.tsx",
		"115",
	],
	["apps/web/src/components/settings/regenerate-secret-key-dialog.tsx", "115"],
	["apps/web/src/components/settings/setup-recovery-key-dialog.tsx", "115"],
	// 116: Signup (including its checkout) and Recovery.
	["apps/web/src/hooks/use-signup-form.ts", "116"],
	["apps/web/src/routes/_auth/recover.tsx", "116"],
	["apps/web/src/lib/recovery-session.ts", "116"],
	// 117: Team avatar upload and removal (`useTeamAvatar`, `image-uploads`).
	["apps/web/src/components/teams/team-settings.tsx", "117"],
	// 118: Vault rename, image, deletion and type conversion (`VaultService`).
	["apps/web/src/routes/_app/vaults/route.tsx", "118"],
	["apps/web/src/routes/_app/vaults/$vaultId/index.tsx", "118"],
	// 119: invitation-link accept and decline (their `/public` handlers require a Session).
	["apps/web/src/routes/_auth/invite.$token.tsx", "119"],
	// 120: Travel Mode unlock-policy check (`AccountSessionManager.verifyUnlockPolicy`).
	["apps/web/src/providers/account-runtime-provider.tsx", "120"],
	// The `ApiProvider` client itself, retained while 107, 115, 116 and public routes use it.
	["apps/web/src/router.tsx", "wiring"],
]);

export const ACCEPTED_OWNERS = new Set([
	"107",
	"115",
	"116",
	"117",
	"118",
	"119",
	"120",
	"wiring",
]);

/**
 * `ApiClient` operations the Server serves without a Session. Each was checked against the
 * Server handler taking no `AuthenticatedRequest`. `teams.invitations.acceptPublic` and
 * `declinePublic` are deliberately absent: their `/public/...` handlers require a Session.
 */
export const PUBLIC_OPERATIONS = new Set([
	"auth.registrationStatus",
	"auth.checkEmail",
	"teams.invitations.public",
	"share.public",
	"share.access",
	"share.emailAccess",
	"share.verifyEmail",
]);

/** `apiQueries` definitions whose operation is in `PUBLIC_OPERATIONS`. */
export const PUBLIC_QUERIES = new Set([
	"auth.registrationStatus",
	"shares.public",
]);

export const DEFINITION_MODULES = new Set([
	"packages/shared/src/api.ts",
	"packages/shared/src/api-query.ts",
	"packages/shared/src/api-client-factory.ts",
	"packages/shared/src/api-session-refresh.ts",
	"packages/core/src/services/api-client.ts",
	"packages/core/src/services/account-resolver.ts",
]);

export const COMPOSITION_MODULES = new Set([
	"packages/core/src/context/platform-context.tsx",
	"packages/core/src/core-context.ts",
]);

const STORED_CLIENT_FACTORIES = [
	"createAccountApiClient",
	"createStoredAccountApiClient",
	"createStaticStoredAccountApiClient",
	"getClientForAccount",
	"createAllAccountApiClients",
	"createSessionRefreshingApiClient",
];
const CLIENT_FACTORIES = [
	"useApiClient",
	"createApiClientForServer",
	...STORED_CLIENT_FACTORIES,
];

const SOURCE_EXTENSIONS = [".ts", ".tsx", ".mts", ".js", ".jsx", ".mjs"];
const IGNORED_DIRECTORIES = new Set([
	"node_modules",
	"dist",
	"build",
	"target",
	"__tests__",
	"testing",
]);
const IGNORED_FILE =
	/\.(?:test|spec|typecheck)\.[cm]?[jt]sx?$|\.gen\.ts$|\.d\.ts$/;

/** Removes comments while keeping string and template contents, so specifiers survive. */
export function stripComments(source) {
	let out = "";
	let index = 0;
	while (index < source.length) {
		const character = source[index];
		const next = source[index + 1];
		if (character === "/" && next === "/") {
			const end = source.indexOf("\n", index);
			index = end < 0 ? source.length : end;
			continue;
		}
		if (character === "/" && next === "*") {
			const end = source.indexOf("*/", index + 2);
			index = end < 0 ? source.length : end + 2;
			out += " ";
			continue;
		}
		if (character === '"' || character === "'" || character === "`") {
			let end = index + 1;
			while (end < source.length && source[end] !== character) {
				if (source[end] === "\\") end++;
				if (character !== "`" && source[end] === "\n") break;
				end++;
			}
			out += source.slice(index, end + 1);
			index = end + 1;
			continue;
		}
		out += character;
		index++;
	}
	return out;
}

function parseSpecifierList(list) {
	const names = [];
	for (const raw of list.split(",")) {
		const entry = raw.trim();
		if (!entry) continue;
		const typeOnly = /^type\s/.test(entry);
		const [imported, local] = entry
			.replace(/^type\s+/, "")
			.split(/\s+as\s+/)
			.map((part) => part.trim());
		names.push({ imported, local: local ?? imported, typeOnly });
	}
	return names;
}

/** Imports and re-exports of one module, with type-only bindings marked. */
export function parseModule(source) {
	const code = stripComments(source);
	const imports = [];
	const reexports = [];
	const starExports = [];
	const localExports = new Set();

	for (const match of code.matchAll(
		/\bimport\s+(type\s+)?([\w$*{}\s,]+?)\s+from\s*["']([^"']+)["']/g,
	)) {
		const [, typeClause, clause, specifier] = match;
		const names = [];
		const braces = clause.match(/\{([\s\S]*)\}/);
		if (braces) names.push(...parseSpecifierList(braces[1]));
		const outside = clause.replace(/\{[\s\S]*\}/, "");
		const namespace = outside.match(/\*\s*as\s+([\w$]+)/);
		if (namespace)
			names.push({ imported: "*", local: namespace[1], typeOnly: false });
		const defaultName = outside
			.replace(/\*\s*as\s+[\w$]+/, "")
			.replace(/,/g, "")
			.trim();
		if (defaultName)
			names.push({ imported: "default", local: defaultName, typeOnly: false });
		imports.push({
			specifier,
			names: names.map((name) => ({
				...name,
				typeOnly: name.typeOnly || Boolean(typeClause),
			})),
		});
	}
	for (const match of code.matchAll(/\bimport\s*\(\s*["']([^"']+)["']\s*\)/g)) {
		imports.push({
			specifier: match[1],
			names: [{ imported: "*", local: "*", typeOnly: false }],
		});
	}
	for (const match of code.matchAll(
		/\bexport\s+(type\s+)?\{([^}]*)\}\s*from\s*["']([^"']+)["']/g,
	)) {
		const [, typeClause, list, specifier] = match;
		for (const name of parseSpecifierList(list)) {
			reexports.push({
				specifier,
				imported: name.imported,
				exported: name.local,
				typeOnly: name.typeOnly || Boolean(typeClause),
			});
		}
	}
	for (const match of code.matchAll(
		/\bexport\s+\*\s*(?:as\s+([\w$]+)\s+)?from\s*["']([^"']+)["']/g,
	)) {
		if (match[1]) {
			reexports.push({
				specifier: match[2],
				imported: "*",
				exported: match[1],
				typeOnly: false,
			});
		} else {
			starExports.push(match[2]);
		}
	}
	const declarations = topLevelDeclarations(code);
	for (const [name, declaration] of declarations) {
		if (declaration.exported) localExports.add(name);
	}
	if (/\bexport\s+default\b/.test(code)) localExports.add("default");
	for (const match of code.matchAll(/\bexport\s+\{([^}]*)\}(?!\s*from)/g)) {
		for (const name of parseSpecifierList(match[1]))
			localExports.add(name.local);
	}
	const importBindings = new Map();
	for (const { specifier, names } of imports) {
		for (const name of names) {
			if (name.local !== "*" || name.imported !== "*")
				importBindings.set(name.local, { specifier, ...name });
		}
	}
	return {
		code,
		imports,
		reexports,
		starExports,
		localExports,
		declarations,
		importBindings,
	};
}

/** Brace/paren/bracket depth at every index, skipping strings and template literals. */
function depthMap(code) {
	const depth = new Int32Array(code.length);
	let level = 0;
	let index = 0;
	while (index < code.length) {
		const character = code[index];
		if (character === '"' || character === "'" || character === "`") {
			let end = index + 1;
			let templateDepth = 0;
			while (end < code.length) {
				if (code[end] === "\\") {
					end += 2;
					continue;
				}
				if (character === "`" && code[end] === "$" && code[end + 1] === "{") {
					templateDepth++;
					end += 2;
					continue;
				}
				if (character === "`" && templateDepth > 0 && code[end] === "}") {
					templateDepth--;
					end++;
					continue;
				}
				if (code[end] === character && templateDepth === 0) break;
				end++;
			}
			for (let at = index; at <= end && at < code.length; at++)
				depth[at] = level;
			index = end + 1;
			continue;
		}
		if (character === "{" || character === "(" || character === "[") {
			depth[index] = level;
			level++;
		} else if (character === "}" || character === ")" || character === "]") {
			level = Math.max(0, level - 1);
			depth[index] = level;
		} else {
			depth[index] = level;
		}
		index++;
	}
	return depth;
}

const DECLARATION_START =
	/^(export\s+)?(?:default\s+)?(?:declare\s+)?(?:async\s+)?(?:function\*?|const|let|var|class|abstract\s+class|enum|interface|type)\s+([\w$]+|\{[^}]*\}|\[[^\]]*\])/;

/**
 * Top-level declarations by name, each with the source text up to the next top-level
 * statement. Reach is computed per declaration, so importing one function from a module does
 * not import every other function in it.
 */
export function topLevelDeclarations(code) {
	const depth = depthMap(code);
	const starts = [];
	for (const match of code.matchAll(/(^|\n)[ \t]*(?=\S)/g)) {
		const at = match.index + match[0].length;
		if (at < code.length && depth[at] === 0) starts.push(at);
	}
	const statements = [];
	for (const [position, start] of starts.entries()) {
		const end = starts[position + 1] ?? code.length;
		const text = code.slice(start, end);
		// A line at depth 0 that continues a statement (`.then(...)`, `}`) belongs to it.
		if (
			statements.length &&
			!/^(?:export|import|const|let|var|function|async|class|abstract|enum|interface|type|declare|default)\b/.test(
				text,
			)
		) {
			statements[statements.length - 1] += text;
			continue;
		}
		statements.push(text);
	}
	const declarations = new Map();
	for (const text of statements) {
		const match = text.match(DECLARATION_START);
		if (!match) continue;
		const exported = Boolean(match[1]);
		const binding = match[2];
		const names = /^[{[]/.test(binding)
			? [
					...binding.matchAll(
						/(?:^|[,{[]|:)\s*(?:\.\.\.)?([\w$]+)\s*(?==|,|[}\]]|$)/g,
					),
				].map((entry) => entry[1])
			: [binding];
		for (const name of names) {
			const previous = declarations.get(name);
			// Overloads and `interface X` + `const X` merge into one declaration.
			declarations.set(name, {
				exported: exported || Boolean(previous?.exported),
				text: previous ? `${previous.text}\n${text}` : text,
			});
		}
	}
	return declarations;
}

function clientBindings(code) {
	const bindings = new Map();
	const factory = CLIENT_FACTORIES.join("|");
	for (const match of code.matchAll(
		new RegExp(
			`\\b(?:const|let)\\s+([\\w$]+)\\s*=\\s*(?:await\\s+)?(?<![\\w$.])(${factory})\\s*\\(`,
			"g",
		),
	)) {
		bindings.set(match[1], match[2]);
	}
	for (const match of code.matchAll(
		new RegExp(
			`\\b(?:const|let)\\s+([\\w$]+)\\s*=\\s*useMemo\\(\\s*\\(\\)\\s*=>\\s*(${factory})\\s*\\(`,
			"g",
		),
	)) {
		bindings.set(match[1], match[2]);
	}
	for (const match of code.matchAll(
		/\b([\w$]+)\s*:\s*(?:ApiClient|DefaultApiClient)\b(?!\s*[<.])/g,
	)) {
		if (!bindings.has(match[1])) bindings.set(match[1], "ApiClient parameter");
	}
	return bindings;
}

/** Legacy access sites in one module's comment-free source. */
export function findSites(code) {
	const sites = [];
	const bindings = clientBindings(code);
	for (const [name, factory] of bindings) {
		const operations = new Set();
		for (const match of code.matchAll(
			new RegExp(
				`(?<![\\w$.])${name.replace(/\$/g, "\\$")}\\s*\\.\\s*([a-z][\\w$]*(?:\\s*\\.\\s*[a-z][\\w$]*)*)\\s*\\(`,
				"g",
			),
		)) {
			operations.add(match[1].replace(/\s+/g, ""));
		}
		const sessionless = factory === "createApiClientForServer";
		const ops = [...operations].sort();
		const authenticated =
			!sessionless &&
			(STORED_CLIENT_FACTORIES.includes(factory) ||
				factory === "ApiClient parameter" ||
				ops.some((op) => !PUBLIC_OPERATIONS.has(op)));
		sites.push({
			kind: sessionless ? "sessionless" : "client",
			label: `${factory}${factory.endsWith("parameter") ? "" : "()"} as ${name}${ops.length ? `: ${ops.join(", ")}` : ""}`,
			authenticated,
			operations: ops,
		});
	}
	const boundFactories = new Set(bindings.values());
	for (const factory of CLIENT_FACTORIES) {
		if (boundFactories.has(factory)) continue;
		if (new RegExp(`(?<![\\w$.])${factory}\\s*\\(`).test(code)) {
			sites.push({
				kind: factory === "createApiClientForServer" ? "sessionless" : "client",
				label: `${factory}()`,
				// An unbound session client escapes into another call (for example a Provider).
				authenticated: factory !== "createApiClientForServer",
				operations: [],
			});
		}
	}
	for (const match of code.matchAll(
		/\bapiQueries\s*\.\s*([\w$]+(?:\s*\.\s*[\w$]+)*)\s*\(/g,
	)) {
		const query = match[1].replace(/\s+/g, "");
		sites.push({
			kind: "query",
			label: `apiQueries.${query}`,
			authenticated: !PUBLIC_QUERIES.has(query),
			operations: [],
		});
	}
	for (const match of code.matchAll(
		/\bcore\s*\.\s*vaults\s*\.\s*([\w$]+)\s*\(/g,
	)) {
		sites.push({
			kind: "service",
			label: `VaultService.${match[1]} (stored legacy token)`,
			authenticated: true,
			operations: [],
		});
	}
	if (/\baccounts\s*\.\s*resolveAccounts\s*\(/.test(code)) {
		sites.push({
			kind: "service",
			label: "AccountResolver.resolveAccounts (stored legacy token)",
			authenticated: true,
			operations: [],
		});
	}
	if (/\brefreshActiveVaults\b/.test(code)) {
		sites.push({
			kind: "service",
			label: "refreshActiveVaults (stored legacy token)",
			authenticated: true,
			operations: [],
		});
	}
	// One entry per label: a query definition used twice is still one resource.
	return [...new Map(sites.map((site) => [site.label, site])).values()];
}

function listSourceFiles(directory) {
	const files = [];
	if (!existsSync(directory)) return files;
	for (const entry of readdirSync(directory, { withFileTypes: true })) {
		if (entry.isDirectory()) {
			if (IGNORED_DIRECTORIES.has(entry.name)) continue;
			files.push(...listSourceFiles(path.join(directory, entry.name)));
		} else if (
			SOURCE_EXTENSIONS.includes(path.extname(entry.name)) &&
			!IGNORED_FILE.test(entry.name)
		) {
			files.push(path.join(directory, entry.name));
		}
	}
	return files;
}

function discoverWorkspacePackages(repoRoot) {
	const packages = new Map();
	const visit = (directory, depth) => {
		if (!existsSync(directory) || depth > 2) return;
		const manifest = path.join(directory, "package.json");
		if (existsSync(manifest)) {
			const { name, exports } = JSON.parse(readFileSync(manifest, "utf8"));
			if (name?.startsWith("@bittery/"))
				packages.set(name, { root: directory, exports: exports ?? {} });
		}
		for (const entry of readdirSync(directory, { withFileTypes: true })) {
			if (entry.isDirectory() && !IGNORED_DIRECTORIES.has(entry.name))
				visit(path.join(directory, entry.name), depth + 1);
		}
	};
	visit(path.join(repoRoot, "packages"), 0);
	return packages;
}

function exportTarget(value) {
	if (typeof value === "string") return value;
	if (value && typeof value === "object")
		return value.default ?? value.import ?? value.types ?? null;
	return null;
}

function resolveFile(candidate) {
	const attempts = [
		candidate,
		...SOURCE_EXTENSIONS.map((extension) => `${candidate}${extension}`),
		...SOURCE_EXTENSIONS.map((extension) =>
			path.join(candidate, `index${extension}`),
		),
	];
	if (/\.js$/.test(candidate)) {
		attempts.push(
			candidate.replace(/\.js$/, ".ts"),
			candidate.replace(/\.js$/, ".tsx"),
		);
	}
	return (
		attempts.find(
			(attempt) => existsSync(attempt) && statSync(attempt).isFile(),
		) ?? null
	);
}

function createResolver(repoRoot, webRoot) {
	const packages = discoverWorkspacePackages(repoRoot);
	return (fromFile, specifier) => {
		if (specifier.startsWith(".")) {
			return resolveFile(path.resolve(path.dirname(fromFile), specifier));
		}
		if (specifier.startsWith("@/") && fromFile.startsWith(webRoot)) {
			return resolveFile(path.join(webRoot, specifier.slice(2)));
		}
		const match = specifier.match(/^(@bittery\/[^/]+)(?:\/(.*))?$/);
		if (!match) return null;
		const workspace = packages.get(match[1]);
		if (!workspace) return null;
		const key = match[2] ? `./${match[2]}` : ".";
		if (typeof workspace.exports === "string") {
			return key === "."
				? resolveFile(path.join(workspace.root, workspace.exports))
				: null;
		}
		const direct = exportTarget(workspace.exports[key]);
		if (direct) return resolveFile(path.join(workspace.root, direct));
		for (const [pattern, value] of Object.entries(workspace.exports)) {
			if (!pattern.includes("*")) continue;
			const [prefix, suffix] = pattern.split("*");
			if (key.startsWith(prefix) && key.endsWith(suffix)) {
				const target = exportTarget(value);
				const wildcard = key.slice(prefix.length, key.length - suffix.length);
				if (target)
					return resolveFile(
						path.join(workspace.root, target.replace("*", wildcard)),
					);
			}
		}
		return null;
	};
}

/** Builds the inventory for the repository at `repoRoot`. */
export function buildInventory({
	repoRoot,
	webDirectory = "apps/web/src",
	owners = OWNERS,
} = {}) {
	const webRoot = path.join(repoRoot, webDirectory);
	const relative = (file) =>
		path.relative(repoRoot, file).split(path.sep).join("/");
	const resolve = createResolver(repoRoot, webRoot);
	const modules = new Map();
	const load = (file) => {
		if (!modules.has(file))
			modules.set(file, parseModule(readFileSync(file, "utf8")));
		return modules.get(file);
	};
	const skipped = (file) =>
		DEFINITION_MODULES.has(relative(file)) ||
		COMPOSITION_MODULES.has(relative(file)) ||
		relative(file).startsWith("packages/api-contract/");

	/** Where `name`, as exported by `file`, is declared, following re-exports by name. */
	const defining = (file, name, seen = new Set()) => {
		const key = `${file}\0${name}`;
		if (seen.has(key)) return [];
		seen.add(key);
		if (name === "*") return [{ file, name }];
		const module = load(file);
		if (module.localExports.has(name)) return [{ file, name }];
		for (const reexport of module.reexports) {
			if (reexport.exported !== name || reexport.typeOnly) continue;
			const target = resolve(file, reexport.specifier);
			return target ? defining(target, reexport.imported, seen) : [];
		}
		for (const specifier of module.starExports) {
			const target = resolve(file, specifier);
			if (!target) continue;
			const found = defining(target, name, seen);
			if (found.length) return found;
		}
		return [];
	};

	/** Declarations one executable import binding stands for. */
	const importTargets = (file, binding) => {
		if (binding.typeOnly) return [];
		const target = resolve(file, binding.specifier);
		if (!target || skipped(target)) return [];
		return defining(target, binding.imported).filter(
			(definition) => !skipped(definition.file),
		);
	};

	const nodeMemo = new Map();
	/**
	 * One declaration's own sites and the declarations it references, locally or through
	 * executable imports. `*` stands for the whole module.
	 */
	const node = (file, name) => {
		const key = `${file}\0${name}`;
		if (nodeMemo.has(key)) return nodeMemo.get(key);
		const module = load(file);
		const declaration = module.declarations.get(name);
		const next = [];
		let sites = [];
		const imported =
			name !== "*" && !declaration
				? module.importBindings.get(name)
				: undefined;
		if (imported) {
			// `export { x }` of an imported binding.
			next.push(...importTargets(file, imported));
		} else if (!declaration) {
			sites = findSites(module.code);
			for (const binding of module.importBindings.values())
				next.push(...importTargets(file, binding));
			for (const reexport of module.reexports)
				next.push(...importTargets(file, reexport));
			for (const specifier of module.starExports) {
				const target = resolve(file, specifier);
				if (target && !skipped(target)) next.push({ file: target, name: "*" });
			}
		} else {
			sites = findSites(declaration.text);
			const referenced = new Set(declaration.text.match(/[A-Za-z_$][\w$]*/g));
			referenced.delete(name);
			for (const identifier of referenced) {
				if (module.declarations.has(identifier)) {
					next.push({ file, name: identifier });
				} else if (module.importBindings.has(identifier)) {
					next.push(
						...importTargets(file, module.importBindings.get(identifier)),
					);
				}
			}
		}
		const value = {
			sites: sites.map((site) => ({ ...site, module: relative(file) })),
			next,
		};
		nodeMemo.set(key, value);
		return value;
	};

	const reachMemo = new Map();
	/** Every legacy site reachable from one declaration, by breadth-first closure. */
	const reach = (file, name) => {
		const startKey = `${file}\0${name}`;
		if (reachMemo.has(startKey)) return reachMemo.get(startKey);
		const seen = new Set([startKey]);
		const queue = [{ file, name }];
		const found = new Map();
		while (queue.length) {
			const current = queue.shift();
			const { sites, next } = node(current.file, current.name);
			for (const site of sites)
				found.set(`${site.module}\0${site.label}`, site);
			for (const target of next) {
				const key = `${target.file}\0${target.name}`;
				if (seen.has(key)) continue;
				seen.add(key);
				queue.push(target);
			}
		}
		const result = [...found.values()];
		reachMemo.set(startKey, result);
		return result;
	};

	/** Sites reached through one executable import binding. */
	const reachImport = (file, binding) =>
		importTargets(file, binding).flatMap((definition) =>
			reach(definition.file, definition.name),
		);

	const webFiles = listSourceFiles(webRoot);
	const callers = [];
	for (const file of webFiles) {
		const module = load(file);
		const sites = findSites(module.code).map((site) => ({
			...site,
			module: relative(file),
			via: null,
		}));
		for (const binding of module.importBindings.values()) {
			const target = resolve(file, binding.specifier);
			if (!target || target.startsWith(webRoot)) continue;
			for (const site of reachImport(file, binding)) {
				sites.push({
					...site,
					via: `${binding.imported} (${binding.specifier})`,
				});
			}
		}
		for (const { specifier, names } of module.imports) {
			if (
				names.some((entry) => entry.local === "*" && entry.imported === "*")
			) {
				const target = resolve(file, specifier);
				if (!target || target.startsWith(webRoot) || skipped(target)) continue;
				for (const site of reach(target, "*"))
					sites.push({ ...site, via: `import("${specifier}")` });
			}
		}
		if (sites.length === 0) continue;
		const caller = relative(file);
		const authenticated = sites.some((site) => site.authenticated);
		const owner = owners.get(caller) ?? (authenticated ? "unowned" : "public");
		callers.push({ caller, owner, authenticated, sites });
	}

	// Web modules importing each caller, so an owner can be checked against its screens.
	for (const entry of callers) entry.importers = [];
	const byFile = new Map(
		callers.map((entry) => [path.join(repoRoot, entry.caller), entry]),
	);
	for (const file of webFiles) {
		for (const { specifier, names } of load(file).imports) {
			if (names.every((name) => name.typeOnly)) continue;
			const target = resolve(file, specifier);
			const entry = target && byFile.get(target);
			if (entry && target !== file) entry.importers.push(relative(file));
		}
	}
	for (const entry of callers) entry.importers.sort();
	callers.sort((left, right) => left.caller.localeCompare(right.caller));
	return {
		callers,
		unowned: callers
			.filter((entry) => entry.owner === "unowned")
			.map((entry) => entry.caller),
		// Owned files that no longer reach an authenticated legacy client (gone, or left with
		// public sites only): remove them from `OWNERS`.
		stale: [...owners.entries()]
			.filter(
				([file, owner]) =>
					owner !== "wiring" &&
					!callers.some(
						(entry) => entry.caller === file && entry.authenticated,
					),
			)
			.map(([file]) => file)
			.sort(),
		misowned: callers
			.filter(
				(entry) =>
					entry.authenticated &&
					entry.owner !== "unowned" &&
					!ACCEPTED_OWNERS.has(entry.owner),
			)
			.map((entry) => entry.caller),
	};
}

export function formatInventory({ callers }) {
	const lines = [];
	for (const entry of callers) {
		lines.push(`${entry.caller} → ${entry.owner}`);
		for (const site of entry.sites) {
			const where = site.via ? `via ${site.via} → ${site.module}: ` : "";
			lines.push(
				`    ${site.authenticated ? "auth  " : "public"} ${where}${site.label}`,
			);
		}
		if (entry.importers.length)
			lines.push(`    used by ${entry.importers.join(", ")}`);
	}
	return lines.join("\n");
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
	const repoRoot = path.resolve(
		path.dirname(fileURLToPath(import.meta.url)),
		"..",
	);
	const inventory = buildInventory({ repoRoot });
	if (process.argv.includes("--json")) {
		console.log(JSON.stringify(inventory, null, 2));
	} else {
		console.log(formatInventory(inventory));
		if (inventory.unowned.length)
			console.log(
				`\nUNOWNED authenticated callers:\n  ${inventory.unowned.join("\n  ")}`,
			);
		if (inventory.stale.length)
			console.log(
				`\nSTALE OWNERS entries (no longer callers):\n  ${inventory.stale.join("\n  ")}`,
			);
	}
	if (
		process.argv.includes("--check") &&
		(inventory.unowned.length ||
			inventory.misowned.length ||
			inventory.stale.length)
	) {
		process.exitCode = 1;
	}
}
