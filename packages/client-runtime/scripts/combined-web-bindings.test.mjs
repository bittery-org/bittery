import assert from "node:assert/strict";
import { readdir, readFile } from "node:fs/promises";
import { dirname, resolve } from "node:path";
import { test } from "node:test";
import { fileURLToPath, pathToFileURL } from "node:url";
import { send, webRuntime } from "./combined-web-bindings.fixture.mjs";

const scriptRoot = dirname(fileURLToPath(import.meta.url));
const combinedRoot =
	process.env.BITTERY_COMBINED_WEB_BINDINGS_ROOT ??
	resolve(scriptRoot, "../../crypto/wasm/generated/wasm-bindgen");
const standaloneRoot = resolve(scriptRoot, "../generated/web");

test("authenticated WASM construction leaves callback-liveness probing to the trusted Worker host", async () => {
	const bindings = await import(
		pathToFileURL(resolve(combinedRoot, "index.js")).href
	);
	const wasm = await readFile(resolve(combinedRoot, "index_bg.wasm"));
	await bindings.default({ module_or_path: wasm });
	const originalSetTimeout = globalThis.setTimeout;
	try {
		globalThis.setTimeout = undefined;
		const missing = webRuntime(bindings);
		missing.free();
		globalThis.setTimeout = () => {
			throw new Error("timer rejected");
		};
		const throwing = webRuntime(bindings);
		throwing.free();
	} finally {
		globalThis.setTimeout = originalSetTimeout;
	}
});

test("one WebAssembly module exposes crypto and the Client Runtime", async () => {
	const productionWasm = (
		await Promise.all(
			[combinedRoot, standaloneRoot].map(async (root) => {
				try {
					return (await readdir(root))
						.filter((name) => name.endsWith("_bg.wasm"))
						.map((name) => resolve(root, name));
				} catch (error) {
					if (error?.code === "ENOENT") return [];
					throw error;
				}
			}),
		)
	).flat();
	const bindings = await import(
		pathToFileURL(resolve(combinedRoot, "index.js")).href
	);
	const wasm = await readFile(resolve(combinedRoot, "index_bg.wasm"));
	await bindings.default({ module_or_path: wasm });

	assert.equal(
		typeof bindings.ubrn_uniffi_bittery_crypto_api_checksum_func_generate_uuid,
		"function",
	);
	assert.equal(
		typeof bindings.ubrn_uniffi_bittery_crypto_api_fn_func_generate_uuid,
		"function",
	);
	assert.equal(typeof bindings.WebClientRuntime, "function");

	const runtime = webRuntime(bindings);
	await runtime.open();
	const projections = [];
	runtime.observe_json(
		"runtime-status",
		JSON.stringify({ type: "runtimeStatus", accountId: null }),
		(value) => {
			projections.push(JSON.parse(value));
			runtime.unobserve("runtime-status");
		},
	);
	assert.deepEqual(projections, [
		{
			type: "runtimeStatus",
			// Revisions cross the boundary as canonical decimal strings, never as
			// JSON numbers, so a u64 past 2^53 survives the trip.
			value: { accountId: null, revision: "1", accounts: [], closed: false },
		},
	]);

	const closePromise = runtime.close();
	assert.ok(closePromise instanceof Promise);
	await closePromise;
	await runtime.close();
	runtime.free();

	const reentrantRuntime = webRuntime(bindings);
	await reentrantRuntime.open();
	let reentrantClose;
	reentrantRuntime.observe_json(
		"reentrant-close",
		JSON.stringify({ type: "runtimeStatus", accountId: null }),
		() => {
			reentrantClose = reentrantRuntime.close();
		},
	);
	assert.ok(reentrantClose instanceof Promise);
	await reentrantClose;
	await reentrantRuntime.close();
	reentrantRuntime.free();

	const platformInvocations = [];
	const openingRuntime = webRuntime(bindings, {
		replica: async () => {
			throw new Error("Replica must stay cold while opening an empty catalog");
		},
		platform: async (requestJson) => {
			platformInvocations.push(requestJson);
			return '{"type":"value","value":null}';
		},
	});
	const openPromise = openingRuntime.open();
	assert.ok(openPromise instanceof Promise);
	await openPromise;
	assert.deepEqual(platformInvocations, [
		'{"type":"get","area":"devicePlain","key":"bittery:runtime:platform-storage:device-catalog"}',
	]);
	await openingRuntime.close();
	openingRuntime.free();

	const failingRuntime = webRuntime(bindings, {
		platform: async () => {
			throw new Error("PRIVATE_BROWSER_QUOTA_DETAIL");
		},
	});
	await assert.rejects(failingRuntime.open(), (error) => {
		assert.match(String(error), /Platform storage invocation failed/);
		assert.doesNotMatch(String(error), /PRIVATE_BROWSER_QUOTA_DETAIL/);
		return true;
	});
	await failingRuntime.close();
	failingRuntime.free();

	assert.deepEqual(productionWasm, [resolve(combinedRoot, "index_bg.wasm")]);
});

test("Replica storage-unavailable startup errors retain their code across WASM and retry explicitly", async () => {
	const bindings = await import(
		pathToFileURL(resolve(combinedRoot, "index.js")).href
	);
	await bindings.default({
		module_or_path: await readFile(resolve(combinedRoot, "index_bg.wasm")),
	});
	let attempts = 0;
	const runtime = webRuntime(bindings, {
		replica: async () => {
			attempts += 1;
			throw Object.assign(new Error("PRIVATE_DATABASE_DETAIL"), {
				code: "STORAGE_UNAVAILABLE",
			});
		},
		platform: async () =>
			JSON.stringify({
				type: "value",
				value: JSON.stringify({
					version: 1,
					accounts: [
						{
							accountId: "account-a",
							activeIncarnation: "generation-a",
							pendingInstall: null,
						},
					],
				}),
			}),
	});
	try {
		for (const expected of [1, 2]) {
			await assert.rejects(runtime.open(), (error) => {
				assert.equal(error.code, "STORAGE_UNAVAILABLE");
				assert.doesNotMatch(String(error), /PRIVATE_DATABASE_DETAIL/);
				return true;
			});
			assert.equal(attempts, expected);
		}
	} finally {
		await runtime.close();
		runtime.free();
	}
});

test("an Account and a Device are gone once both storages say so", async () => {
	const bindings = await import(
		pathToFileURL(resolve(combinedRoot, "index.js")).href
	);
	const wasm = await readFile(resolve(combinedRoot, "index_bg.wasm"));
	await bindings.default({ module_or_path: wasm });
	for (const [request, scope] of [
		[
			{ type: "removeAccount", accountId: "account" },
			{ type: "account", accountId: "account" },
		],
		[{ type: "wipe" }, { type: "device" }],
	]) {
		const runtime = webRuntime(bindings, {
			replica: async () => '{"type":"deleted"}',
		});
		await runtime.open();
		assert.deepEqual(await send(runtime, "teardown", request), {
			type: "succeeded",
			value: { type: "teardown", scope, status: "complete" },
		});
		await runtime.close();
		runtime.free();
	}
});

test("a Wipe ends a Sign-in that waits for the Server", async () => {
	const bindings = await import(
		pathToFileURL(resolve(combinedRoot, "index.js")).href
	);
	const wasm = await readFile(resolve(combinedRoot, "index_bg.wasm"));
	await bindings.default({ module_or_path: wasm });

	let releaseTransport;
	let markTransportEntered;
	const transportReleased = new Promise((resolve) => {
		releaseTransport = resolve;
	});
	const transportEntered = new Promise((resolve) => {
		markTransportEntered = resolve;
	});
	const runtime = webRuntime(bindings, {
		replica: async () => '{"type":"deleted"}',
		http: async () => {
			markTransportEntered();
			await transportReleased;
			return '{"type":"networkFailure"}';
		},
	});
	await runtime.open();

	const signingIn = send(runtime, "sign-in", {
		type: "signIn",
		serverUrl: "https://server.test",
		email: "person@example.test",
		masterPassword: "UNIQUE_MASTER_PASSWORD",
		secretKey: "A3-ABCDEF-GHIJKL-MNOPQ-RSTUV-WXYZ2",
		insecureTransportConfirmed: false,
	});
	await transportEntered;
	const projections = [];
	runtime.observe_json(
		"status",
		JSON.stringify({ type: "runtimeStatus", accountId: null }),
		(json) => projections.push(JSON.parse(json)),
	);
	const wiped = await send(runtime, "wipe", { type: "wipe" });

	assert.equal(wiped.value.status, "complete");
	assert.equal((await signingIn).type, "failed");
	assert.deepEqual(projections.at(-1).value.accounts, []);
	releaseTransport();

	runtime.unobserve("status");
	await runtime.close();
	runtime.free();
});
