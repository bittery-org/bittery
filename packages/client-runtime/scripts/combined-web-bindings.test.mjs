import assert from "node:assert/strict";
import { readdir, readFile } from "node:fs/promises";
import { dirname, resolve } from "node:path";
import { test } from "node:test";
import { setTimeout as delay } from "node:timers/promises";
import { fileURLToPath, pathToFileURL } from "node:url";
import { runInNewContext } from "node:vm";
import { Worker } from "node:worker_threads";
import { takeFullOwnedUint8ArrayIntrinsic } from "../src/binary-intrinsics.ts";
import {
	unavailableDownloadSink,
	unavailableUploadSource,
	unavailableVaultImageArtifact,
	unavailableVaultImageSource,
	webRuntime,
} from "./combined-web-bindings.fixture.mjs";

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

test("the production WASM bridge claims, copies, digests, publishes, and retires a Vault image", async () => {
	const bindings = await import(
		pathToFileURL(resolve(combinedRoot, "index.js")).href
	);
	const wasm = await readFile(resolve(combinedRoot, "index_bg.wasm"));
	await bindings.default({ module_or_path: wasm });
	let sourceRead = false;
	let published;
	const artifacts = {
		invoke: async (requestJson, binaryChunk) => {
			const request = JSON.parse(requestJson);
			if (request.type === "begin")
				return { controlResponseJson: '{"type":"begun"}' };
			if (request.type === "writeChunk") {
				assert.deepEqual(Array.from(binaryChunk), [97, 98, 99]);
				binaryChunk.fill(0);
				return {
					controlResponseJson: '{"type":"chunkWritten","result":"stored"}',
				};
			}
			if (request.type === "publish") {
				published = request.metadata;
				return {
					controlResponseJson: '{"type":"published","result":"published"}',
				};
			}
			if (request.type === "wipe")
				return { controlResponseJson: '{"type":"wiped"}' };
			throw new Error(`unexpected Vault image artifact ${request.type}`);
		},
	};
	const sources = {
		invoke: async (requestJson) => {
			const request = JSON.parse(requestJson);
			if (request.type === "claim")
				return { controlResponseJson: '{"type":"claimed"}' };
			if (request.type === "read" && !sourceRead) {
				sourceRead = true;
				return {
					controlResponseJson: '{"type":"chunk"}',
					binaryChunk: new Uint8Array([97, 98, 99]),
				};
			}
			if (request.type === "read")
				return { controlResponseJson: '{"type":"end"}' };
			if (request.type === "close")
				return { controlResponseJson: '{"type":"closed"}' };
			if (request.type === "retireRuntime")
				return { controlResponseJson: '{"type":"retired"}' };
			throw new Error(`unexpected Vault image source ${request.type}`);
		},
	};
	const runtime = bindings.WebClientRuntime.withConfiguredHost(
		async () => {
			throw new Error("Replica must stay cold while opening an empty catalog");
		},
		async (requestJson) =>
			JSON.parse(requestJson).type === "get"
				? '{"type":"value","value":null}'
				: '{"type":"done"}',
		async () => '{"type":"networkFailure"}',
		() => undefined,
		{
			invoke: async () => ({ controlResponseJson: '{"type":"deviceWiped"}' }),
			close: () => undefined,
		},
		"vault-image-bridge",
		"web",
		"1.0.0",
		unavailableDownloadSink(),
		unavailableUploadSource(),
		takeFullOwnedUint8ArrayIntrinsic,
		artifacts,
		sources,
		"runtime-vault-image",
	);
	await runtime.open();
	const metadata = JSON.parse(
		await runtime.prepareVaultImageForOperation(
			"runtime-vault-image",
			"account-a",
			"operation-a",
			"vault-a",
			"capability-a",
			"image/png",
			3n,
		),
	);
	assert.equal(
		metadata.sha256,
		"ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad",
	);
	assert.deepEqual(published, metadata);
	await runtime.close();
	runtime.free();
});

test("a missing or throwing WASM timer parks persistent sink cleanup after one attempt", async () => {
	for (const mode of ["missing", "throwing"]) {
		const worker = new Worker(
			new URL("./combined-web-bindings-timer-worker.mjs", import.meta.url),
			{
				workerData: {
					mode,
					bindings: resolve(combinedRoot, "index.js"),
					wasm: resolve(combinedRoot, "index_bg.wasm"),
				},
			},
		);
		const timeout = new AbortController();
		try {
			const result = await Promise.race([
				new Promise((resolveMessage, rejectMessage) => {
					worker.once("message", resolveMessage);
					worker.once("error", rejectMessage);
					worker.once("exit", (code) => {
						if (code !== 0)
							rejectMessage(new Error(`timer worker exited ${code}`));
					});
				}),
				delay(5_000, undefined, { signal: timeout.signal }).then(() => {
					throw new Error(`timer worker timed out (${mode})`);
				}),
			]);
			if (result.error) throw new Error(result.error);
			assert.deepEqual(result, { attempts: 1, settled: false });
		} finally {
			timeout.abort();
			// The unavailable timer deliberately parks cleanup forever, so this isolated
			// owner is terminated instead of awaiting Runtime.close().
			await worker.terminate();
		}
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

test("the production module exposes no Attachment bridge test harness", async () => {
	if (process.env.BITTERY_BINDING_TEST_HARNESS === "1") return;
	const bindings = await import(
		pathToFileURL(resolve(combinedRoot, "index.js")).href
	);
	assert.equal(bindings.WebAttachmentBridgeTestHarness, undefined);
});

test("the feature-only WASM harness exercises the closed transfer bridge", {
	skip: process.env.BITTERY_BINDING_TEST_HARNESS !== "1",
}, async () => {
	const bindings = await import(
		pathToFileURL(resolve(combinedRoot, "index.js")).href
	);
	const wasm = await readFile(resolve(combinedRoot, "index_bg.wasm"));
	await bindings.default({ module_or_path: wasm });

	assert.equal(typeof bindings.WebAttachmentBridgeTestHarness, "function");
	assert.equal(
		typeof bindings.WebAttachmentUploadSourceBridgeTestHarness,
		"function",
	);
	let resolveHeldSourceRead;
	let resolveHeldSourceClose;
	let heldSourceCloseCalls = 0;
	const heldSourcePlaintext = new Uint8Array([42]);
	const uploadSourceExecutor = {
		invoke(requestJson) {
			const request = JSON.parse(requestJson);
			if (request.type === "claim")
				return Promise.resolve({
					controlResponseJson: JSON.stringify({ type: "claimed" }),
				});
			if (request.type === "read")
				return new Promise((resolve) => {
					resolveHeldSourceRead = resolve;
				});
			assert.equal(request.type, "close");
			heldSourceCloseCalls += 1;
			resolveHeldSourceRead({
				controlResponseJson: JSON.stringify({ type: "chunk" }),
				binaryChunk: heldSourcePlaintext,
			});
			return new Promise((resolve) => {
				resolveHeldSourceClose = resolve;
			});
		},
	};
	const sourceHarness = new bindings.WebAttachmentUploadSourceBridgeTestHarness(
		uploadSourceExecutor,
		takeFullOwnedUint8ArrayIntrinsic,
	);
	await sourceHarness.claim();
	let cancelledReadSettled = false;
	const cancelledRead = sourceHarness.cancel_read().then((result) => {
		cancelledReadSettled = true;
		return result;
	});
	await delay(0);
	assert.equal(heldSourceCloseCalls, 1);
	assert.equal(cancelledReadSettled, false);
	resolveHeldSourceClose({
		controlResponseJson: JSON.stringify({ type: "closed" }),
	});
	assert.equal(await cancelledRead, "cancelled");
	assert.deepEqual([...heldSourcePlaintext], [0]);

	for (const invalidResponse of [
		{ controlResponseJson: "{", binary: true },
		{ controlResponseJson: JSON.stringify({ type: "chunk" }) },
		{ controlResponseJson: JSON.stringify({ type: "end" }), binary: true },
		{ controlResponseJson: JSON.stringify({ type: "claimed" }), binary: true },
		{ controlResponseJson: JSON.stringify({ type: "closed" }), binary: true },
		{ controlResponseJson: JSON.stringify({ type: "retired" }), binary: true },
		{
			controlResponseJson: JSON.stringify({ type: "retirementCompleted" }),
			binary: true,
		},
		{
			controlResponseJson: JSON.stringify({ type: "sourceFailure" }),
			binary: true,
		},
		{
			controlResponseJson: JSON.stringify({ type: "cancelled" }),
			binary: true,
		},
		{
			controlResponseJson: JSON.stringify({ type: "invariantViolation" }),
			binary: true,
		},
		{
			controlResponseJson: JSON.stringify({ type: "chunk" }),
			binary: true,
			extra: true,
		},
	]) {
		let alias;
		const executor = {
			invoke(requestJson) {
				const request = JSON.parse(requestJson);
				if (request.type === "claim")
					return Promise.resolve({
						controlResponseJson: JSON.stringify({ type: "claimed" }),
					});
				assert.equal(request.type, "read");
				if (invalidResponse.binary) alias = new Uint8Array([9, 8, 7]);
				return Promise.resolve({
					controlResponseJson: invalidResponse.controlResponseJson,
					...(alias === undefined ? {} : { binaryChunk: alias }),
					...(invalidResponse.extra ? { extra: true } : {}),
				});
			},
		};
		const adversarial = new bindings.WebAttachmentUploadSourceBridgeTestHarness(
			executor,
			takeFullOwnedUint8ArrayIntrinsic,
		);
		await adversarial.claim();
		await assert.rejects(adversarial.read_once(), /Invariant|Source|Cancelled/);
		if (alias !== undefined) assert.deepEqual([...alias], [0, 0, 0]);
	}

	const partialBacking = new Uint8Array([9, 1, 2, 8]);
	const partialSource = new bindings.WebAttachmentUploadSourceBridgeTestHarness(
		{
			invoke(requestJson) {
				const request = JSON.parse(requestJson);
				return Promise.resolve(
					request.type === "claim"
						? { controlResponseJson: JSON.stringify({ type: "claimed" }) }
						: {
								controlResponseJson: JSON.stringify({ type: "chunk" }),
								binaryChunk: new Uint8Array(partialBacking.buffer, 1, 2),
							},
				);
			},
		},
		takeFullOwnedUint8ArrayIntrinsic,
	);
	await partialSource.claim();
	await assert.rejects(partialSource.read_once(), /Invariant/);
	assert.deepEqual([...partialBacking], [0, 0, 0, 0]);
	const dataViewBacking = new Uint8Array([6, 5, 4, 3]);
	const dataViewSource =
		new bindings.WebAttachmentUploadSourceBridgeTestHarness(
			{
				invoke(requestJson) {
					const request = JSON.parse(requestJson);
					return Promise.resolve(
						request.type === "claim"
							? { controlResponseJson: JSON.stringify({ type: "claimed" }) }
							: {
									controlResponseJson: JSON.stringify({ type: "chunk" }),
									binaryChunk: new DataView(dataViewBacking.buffer, 1, 2),
								},
					);
				},
			},
			takeFullOwnedUint8ArrayIntrinsic,
		);
	await dataViewSource.claim();
	await assert.rejects(dataViewSource.read_once(), /Invariant/);
	assert.deepEqual([...dataViewBacking], [0, 0, 0, 0]);

	for (const property of [
		"buffer",
		"byteOffset",
		"byteLength",
		Symbol.iterator,
		"at",
		"01",
	]) {
		let getterCalls = 0;
		const hostileBytes = new Uint8Array([7, 6, 5]);
		Object.defineProperty(hostileBytes, property, {
			configurable: true,
			get() {
				getterCalls += 1;
				throw new Error(`hostile ${String(property)} getter`);
			},
		});
		const hostileSource =
			new bindings.WebAttachmentUploadSourceBridgeTestHarness(
				{
					invoke(requestJson) {
						const request = JSON.parse(requestJson);
						return Promise.resolve(
							request.type === "claim"
								? {
										controlResponseJson: JSON.stringify({ type: "claimed" }),
									}
								: {
										controlResponseJson: JSON.stringify({ type: "chunk" }),
										binaryChunk: hostileBytes,
									},
						);
					},
				},
				takeFullOwnedUint8ArrayIntrinsic,
			);
		await hostileSource.claim();
		await assert.rejects(hostileSource.read_once(), /Invariant/);
		assert.equal(getterCalls, 0);
		assert.deepEqual(
			Uint8Array.prototype.slice.call(hostileBytes),
			new Uint8Array(3),
		);
	}

	const sharedBacking = new Uint8Array(new SharedArrayBuffer(3));
	sharedBacking.set([4, 5, 6]);
	const sharedSource = new bindings.WebAttachmentUploadSourceBridgeTestHarness(
		{
			invoke: async (requestJson) =>
				JSON.parse(requestJson).type === "claim"
					? { controlResponseJson: JSON.stringify({ type: "claimed" }) }
					: {
							controlResponseJson: JSON.stringify({ type: "chunk" }),
							binaryChunk: sharedBacking,
						},
		},
		takeFullOwnedUint8ArrayIntrinsic,
	);
	await sharedSource.claim();
	await assert.rejects(sharedSource.read_once(), /Invariant/);
	assert.deepEqual([...sharedBacking], [0, 0, 0]);

	const crossRealmBytes = runInNewContext("new Uint8Array([3, 2, 1])");
	const crossRealmSource =
		new bindings.WebAttachmentUploadSourceBridgeTestHarness(
			{
				invoke: async (requestJson) =>
					JSON.parse(requestJson).type === "claim"
						? { controlResponseJson: JSON.stringify({ type: "claimed" }) }
						: {
								controlResponseJson: JSON.stringify({ type: "chunk" }),
								binaryChunk: crossRealmBytes,
							},
			},
			takeFullOwnedUint8ArrayIntrinsic,
		);
	await crossRealmSource.claim();
	assert.equal(await crossRealmSource.read_once(), "chunk:3");
	assert.deepEqual(
		[...Uint8Array.prototype.slice.call(crossRealmBytes)],
		[0, 0, 0],
	);

	const detachedBytes = new Uint8Array([8, 9]);
	structuredClone(detachedBytes.buffer, { transfer: [detachedBytes.buffer] });
	const detachedSource =
		new bindings.WebAttachmentUploadSourceBridgeTestHarness(
			{
				invoke: async (requestJson) =>
					JSON.parse(requestJson).type === "claim"
						? { controlResponseJson: JSON.stringify({ type: "claimed" }) }
						: {
								controlResponseJson: JSON.stringify({ type: "chunk" }),
								binaryChunk: detachedBytes,
							},
			},
			takeFullOwnedUint8ArrayIntrinsic,
		);
	await detachedSource.claim();
	await assert.rejects(detachedSource.read_once(), /Invariant/);
	assert.equal(
		Object.getOwnPropertyDescriptor(
			ArrayBuffer.prototype,
			"byteLength",
		).get.call(detachedBytes.buffer),
		0,
	);

	const transferRequests = [];
	let pendingTransfer;
	let resolveForegroundAbort;
	let resolveForegroundFinish;
	let resolveForegroundWrite;
	let foregroundAbortCalls = 0;
	let holdForegroundAbort = false;
	let holdForegroundFinish = false;
	let holdForegroundWrite = false;
	let foregroundFinishOutcome = {
		type: "uploaded",
		ciphertextSha256: "0".repeat(64),
	};
	const binaryExecutor = {
		invoke(requestJson) {
			assert.equal(this, binaryExecutor);
			const request = JSON.parse(requestJson);
			transferRequests.push(request);
			if (request.type === "openDownload" && pendingTransfer) {
				return pendingTransfer.promise;
			}
			const response =
				request.type === "openDownload"
					? { type: "downloadOpened" }
					: { type: "cancelled" };
			return Promise.resolve({
				controlResponseJson: JSON.stringify(response),
			});
		},
		close() {
			assert.equal(this, binaryExecutor);
		},
		beginForegroundUpload() {
			assert.equal(this, binaryExecutor);
			return "foreground-binding";
		},
		writeForegroundUpload() {
			if (holdForegroundWrite)
				return new Promise((resolve) => {
					resolveForegroundWrite = resolve;
				});
			return Promise.resolve();
		},
		finishForegroundUpload() {
			if (holdForegroundFinish)
				return new Promise((resolve) => {
					resolveForegroundFinish = resolve;
				});
			return Promise.resolve(foregroundFinishOutcome);
		},
		abortForegroundUpload(transferId) {
			assert.equal(this, binaryExecutor);
			assert.equal(transferId, "foreground-binding");
			foregroundAbortCalls += 1;
			if (!holdForegroundAbort) return Promise.resolve();
			return new Promise((resolve) => {
				resolveForegroundAbort = resolve;
			});
		},
	};
	const harness = new bindings.WebAttachmentBridgeTestHarness(binaryExecutor);
	for (const type of [
		"claimed",
		"chunk",
		"end",
		"closed",
		"retired",
		"retirementCompleted",
		"sourceFailure",
		"cancelled",
		"invariantViolation",
	]) {
		assert.equal(
			harness.parse_upload_source_answer(JSON.stringify({ type })),
			type,
		);
	}
	for (const invalidAnswer of [
		null,
		[],
		"claimed",
		{},
		{ type: null },
		{ type: "unknown" },
		{ type: "claimed", extra: true },
	]) {
		assert.throws(
			() => harness.parse_upload_source_answer(JSON.stringify(invalidAnswer)),
			/Invariant/,
		);
	}
	for (const [outcome, expected] of [
		[
			{ type: "uploaded", ciphertextSha256: "0".repeat(64) },
			`uploaded:${"0".repeat(64)}`,
		],
		[{ type: "notDispatched" }, "notDispatched"],
		[{ type: "rejected", status: 403 }, "rejected:403"],
		[{ type: "rejected", status: 300 }, "rejected:300"],
		[{ type: "rejected", status: 599 }, "rejected:599"],
		[{ type: "ambiguous" }, "ambiguous"],
	]) {
		foregroundFinishOutcome = outcome;
		await harness.open_foreground_upload();
		assert.equal(await harness.finish_foreground_upload(), expected);
	}
	for (const invalidOutcome of [
		{ type: "rejected", status: 0 },
		{ type: "rejected", status: 100 },
		{ type: "rejected", status: 204 },
		{ type: "rejected", status: 299 },
		{ type: "rejected", status: 600 },
		{ type: "ambiguous", message: "network failure after dispatch" },
	]) {
		foregroundFinishOutcome = invalidOutcome;
		await harness.open_foreground_upload();
		await assert.rejects(harness.finish_foreground_upload(), /Invariant/);
		await delay(0);
	}
	holdForegroundAbort = true;
	foregroundAbortCalls = 0;
	await harness.open_foreground_upload();
	let foregroundAbortSettled = false;
	const foregroundAbort = harness.abort_foreground_upload().then(() => {
		foregroundAbortSettled = true;
	});
	await Promise.resolve();
	assert.equal(foregroundAbortSettled, false);
	assert.equal(foregroundAbortCalls, 1);
	resolveForegroundAbort();
	await foregroundAbort;
	assert.equal(foregroundAbortSettled, true);

	holdForegroundFinish = true;
	holdForegroundAbort = true;
	foregroundAbortCalls = 0;
	await harness.open_foreground_upload();
	let cancelledFinishSettled = false;
	const cancelledFinish = harness.cancel_foreground_finish().then((result) => {
		cancelledFinishSettled = true;
		return result;
	});
	await delay(0);
	assert.equal(foregroundAbortCalls, 1);
	assert.equal(cancelledFinishSettled, false);
	resolveForegroundFinish({ type: "cancelled" });
	await delay(0);
	assert.equal(cancelledFinishSettled, false);
	resolveForegroundAbort();
	assert.equal(await cancelledFinish, "cancelled");
	holdForegroundFinish = false;
	holdForegroundAbort = false;

	holdForegroundWrite = true;
	holdForegroundAbort = true;
	foregroundAbortCalls = 0;
	await harness.open_foreground_upload();
	let cancelledWriteSettled = false;
	const cancelledWrite = harness.cancel_foreground_write().then((result) => {
		cancelledWriteSettled = true;
		return result;
	});
	await delay(0);
	assert.equal(foregroundAbortCalls, 1);
	assert.equal(cancelledWriteSettled, false);
	resolveForegroundWrite();
	await delay(0);
	assert.equal(cancelledWriteSettled, false);
	resolveForegroundAbort();
	assert.equal(await cancelledWrite, "cancelled");
	holdForegroundWrite = false;
	holdForegroundAbort = false;

	let configuredBinaryCloses = 0;
	const configuredBinary = {
		invoke: async () => {
			throw new Error("no transfer is reachable before open");
		},
		close() {
			assert.equal(this, configuredBinary);
			configuredBinaryCloses += 1;
		},
	};
	const configured = bindings.WebClientRuntime.withConfiguredHost(
		async () => {
			throw new Error("Replica stays cold before open");
		},
		async () => {
			throw new Error("Platform storage stays cold before open");
		},
		async () => '{"type":"networkFailure"}',
		() => undefined,
		configuredBinary,
		"client-test",
		"web",
		"1.0.0",
		unavailableDownloadSink(),
		unavailableUploadSource(),
		takeFullOwnedUint8ArrayIntrinsic,
		unavailableVaultImageArtifact(),
		unavailableVaultImageSource(),
		"runtime-vault-image",
	);
	configured.free();
	assert.equal(configuredBinaryCloses, 1);
	await harness.open_download("https://objects.test/source?opaque=credential");
	const opened = transferRequests.at(-1);
	assert.equal(opened.type, "openDownload");
	assert.equal(opened.url, "https://objects.test/source?opaque=credential");
	assert.deepEqual(opened.headers, [{ name: "x-signed", value: "opaque" }]);
	assert.equal(opened.storageKey, undefined);
	harness.drop_download();
	await Promise.resolve();
	const droppedCancel = transferRequests.at(-1);
	assert.equal(droppedCancel.type, "cancelTransfer");

	let pendingCallback;
	pendingTransfer = {};
	pendingTransfer.promise = new Promise(() => {});
	const abandoned = new Promise((resolve) => {
		pendingCallback = resolve;
	});
	harness.start_pending_download(
		"https://objects.test/pending?opaque=credential",
		pendingCallback,
	);
	await Promise.resolve();
	const pendingOpened = transferRequests.at(-1);
	assert.equal(pendingOpened.type, "openDownload");
	assert.notEqual(pendingOpened.transferId, opened.transferId);
	assert.equal(pendingOpened.storageKey, undefined);
	harness.close();
	assert.equal(await abandoned, "abandoned");
	await Promise.resolve();
	assert.equal(transferRequests.at(-1).type, "cancelTransfer");

	harness.free();
});

test("Web teardown destroys the ciphertext spool and converges", async () => {
	const bindings = await import(
		pathToFileURL(resolve(combinedRoot, "index.js")).href
	);
	const wasm = await readFile(resolve(combinedRoot, "index_bg.wasm"));
	await bindings.default({ module_or_path: wasm });

	const composed = (spoolResponse) => {
		const spoolRequests = [];
		const replicaRequests = [];
		const platformRequests = [];
		const runtime = bindings.WebClientRuntime.withConfiguredHost(
			async (requestJson) => {
				const request = JSON.parse(requestJson);
				replicaRequests.push(request);
				if (request.type === "deleteAccount")
					return '{"type":"accountDeleted"}';
				if (request.type === "wipeDevice") return '{"type":"deviceWiped"}';
				throw new Error(`unexpected Replica request ${request.type}`);
			},
			async (requestJson) => {
				const request = JSON.parse(requestJson);
				platformRequests.push(request);
				return request.type === "get"
					? '{"type":"value","value":null}'
					: '{"type":"done"}';
			},
			async () => '{"type":"networkFailure"}',
			() => undefined,
			{
				invoke: async (requestJson) => {
					const request = JSON.parse(requestJson);
					spoolRequests.push(request);
					return {
						controlResponseJson: JSON.stringify(spoolResponse(request)),
					};
				},
				close: () => undefined,
			},
			"client-teardown",
			"web",
			"1.0.0",
			unavailableDownloadSink(),
			unavailableUploadSource(),
			takeFullOwnedUint8ArrayIntrinsic,
			unavailableVaultImageArtifact(),
			unavailableVaultImageSource(),
			"runtime-vault-image",
		);
		return {
			runtime,
			spoolRequests,
			replicaRequests,
			platformRequests,
		};
	};

	const honest = (request) =>
		request.type === "wipeDevice"
			? { type: "deviceWiped" }
			: { type: "accountDeleted" };

	const removal = composed(honest);
	await removal.runtime.open();
	assert.deepEqual(
		JSON.parse(
			await removal.runtime.request_json(
				"remove",
				'{"type":"removeAccount","accountId":"account-teardown"}',
			),
		),
		{
			type: "succeeded",
			value: {
				type: "teardown",
				scope: { type: "account", accountId: "account-teardown" },
				status: "complete",
			},
		},
	);
	assert.deepEqual(removal.spoolRequests, [
		{ type: "deleteAccount", accountId: "account-teardown" },
	]);
	await removal.runtime.close();
	removal.runtime.free();

	const wipe = composed(honest);
	await wipe.runtime.open();
	assert.deepEqual(
		JSON.parse(await wipe.runtime.request_json("wipe", '{"type":"wipe"}')),
		{
			type: "succeeded",
			value: {
				type: "teardown",
				scope: { type: "device" },
				status: "complete",
			},
		},
	);
	assert.deepEqual(wipe.spoolRequests, [{ type: "wipeDevice" }]);
	await wipe.runtime.close();
	wipe.runtime.free();

	// A right-shaped answer for the wrong scope is a failure, not convergence.
	const crossed = composed(() => ({ type: "deviceWiped" }));
	await crossed.runtime.open();
	assert.deepEqual(
		JSON.parse(
			await crossed.runtime.request_json(
				"remove",
				'{"type":"removeAccount","accountId":"account-teardown"}',
			),
		),
		{
			type: "succeeded",
			value: {
				type: "teardown",
				scope: { type: "account", accountId: "account-teardown" },
				status: "incomplete",
				failures: ["hostCleanup"],
			},
		},
	);
	await crossed.runtime.close();
	crossed.runtime.free();
});

test("an observation admitted while a Wipe waits is caught up before it is resumed", async () => {
	const bindings = await import(
		pathToFileURL(resolve(combinedRoot, "index.js")).href
	);
	const wasm = await readFile(resolve(combinedRoot, "index_bg.wasm"));
	await bindings.default({ module_or_path: wasm });

	// The Wipe waits behind a Sign-in that holds the teardown admission lock across its
	// transport call. That wait is the one window where an observation is admitted after the
	// Wipe suspended every live sink and before the Runtime fences new observations.
	let releaseTransport;
	let markTransportEntered;
	const transportReleased = new Promise((resolve) => {
		releaseTransport = resolve;
	});
	const transportEntered = new Promise((resolve) => {
		markTransportEntered = resolve;
	});
	const runtime = webRuntime(bindings, {
		replica: async (requestJson) =>
			JSON.parse(requestJson).type === "wipeDevice"
				? '{"type":"deviceWiped"}'
				: '{"type":"accountDeleted"}',
		http: async () => {
			markTransportEntered();
			await transportReleased;
			return '{"type":"networkFailure"}';
		},
	});
	await runtime.open();

	const signingIn = runtime.request_json(
		"sign-in",
		JSON.stringify({
			type: "signIn",
			serverUrl: "https://server.test",
			email: "person@example.test",
			masterPassword: "UNIQUE_MASTER_PASSWORD",
			secretKey: "A3-ABCDEF-GHIJKL-MNOPQ-RSTUV-WXYZ2",
			insecureTransportConfirmed: false,
		}),
	);
	await transportEntered;
	const wiping = runtime.request_json("wipe", '{"type":"wipe"}');
	await Promise.resolve();

	const projections = [];
	runtime.observe_json(
		"admitted-mid-wipe",
		JSON.stringify({ type: "runtimeStatus", accountId: null }),
		(json) => projections.push(JSON.parse(json)),
	);
	// The Wipe already suspended every live sink, so this one must stay silent too.
	assert.deepEqual(projections, []);

	releaseTransport();
	assert.equal(JSON.parse(await signingIn).type, "failed");
	// Resuming a sink that was never suspended traps the WebAssembly module. Reaching this
	// answer at all is the proof that suspend, catch-up, and resume stayed balanced.
	const wiped = JSON.parse(await wiping);
	assert.equal(wiped.type, "succeeded");
	assert.equal(wiped.value.type, "teardown");
	assert.deepEqual(wiped.value.scope, { type: "device" });

	runtime.unobserve("admitted-mid-wipe");
	await runtime.close();
	runtime.free();
});

// One composition for the two host-cleanup failure tests. Every seam but the ciphertext spool
// answers honestly, so whatever the teardown reports is the spool's doing and nothing else's.
const teardownRuntime = (bindings, spoolInvoke) => {
	const spoolRequests = [];
	const runtime = bindings.WebClientRuntime.withConfiguredHost(
		async (requestJson) => {
			const request = JSON.parse(requestJson);
			if (request.type === "deleteAccount") return '{"type":"accountDeleted"}';
			if (request.type === "wipeDevice") return '{"type":"deviceWiped"}';
			throw new Error(`unexpected Replica request ${request.type}`);
		},
		async (requestJson) =>
			JSON.parse(requestJson).type === "get"
				? '{"type":"value","value":null}'
				: '{"type":"done"}',
		async () => '{"type":"networkFailure"}',
		() => undefined,
		{
			invoke: async (requestJson) => {
				const request = JSON.parse(requestJson);
				spoolRequests.push(request);
				return spoolInvoke(request, spoolRequests.length);
			},
			close: () => undefined,
		},
		"client-teardown",
		"web",
		"1.0.0",
		unavailableDownloadSink(),
		unavailableUploadSource(),
		takeFullOwnedUint8ArrayIntrinsic,
		unavailableVaultImageArtifact(),
		unavailableVaultImageSource(),
		"runtime-vault-image",
	);
	return { runtime, spoolRequests };
};

test("a spool answer that smuggles side-channel bytes cannot converge a teardown", async () => {
	const bindings = await import(
		pathToFileURL(resolve(combinedRoot, "index.js")).href
	);
	const wasm = await readFile(resolve(combinedRoot, "index_bg.wasm"));
	await bindings.default({ module_or_path: wasm });

	// The scope is the one that was asked for, but destruction has no side channel. A host that
	// returns bytes anyway is not answering the question this phase asked.
	const { runtime, spoolRequests } = teardownRuntime(bindings, (request) => ({
		controlResponseJson: JSON.stringify(
			request.type === "wipeDevice"
				? { type: "deviceWiped" }
				: { type: "accountDeleted" },
		),
		bytes: new ArrayBuffer(8),
	}));
	await runtime.open();

	assert.deepEqual(
		JSON.parse(
			await runtime.request_json(
				"remove",
				'{"type":"removeAccount","accountId":"account-teardown"}',
			),
		),
		{
			type: "succeeded",
			value: {
				type: "teardown",
				scope: { type: "account", accountId: "account-teardown" },
				status: "incomplete",
				failures: ["hostCleanup"],
			},
		},
	);
	assert.deepEqual(spoolRequests, [
		{ type: "deleteAccount", accountId: "account-teardown" },
	]);

	await runtime.close();
	runtime.free();
});

test("a throwing spool executor reports host cleanup and an identical retry converges", async () => {
	const bindings = await import(
		pathToFileURL(resolve(combinedRoot, "index.js")).href
	);
	const wasm = await readFile(resolve(combinedRoot, "index_bg.wasm"));
	await bindings.default({ module_or_path: wasm });

	// This joins the two halves the earlier tests prove apart: the TypeScript executor throws an
	// opaque invocation error, and Core turns a failed host-cleanup call into the named phase.
	const { runtime, spoolRequests } = teardownRuntime(
		bindings,
		(request, attempt) => {
			if (attempt === 1) throw new Error("OPFS_QUOTA_DETAIL");
			return {
				controlResponseJson: JSON.stringify(
					request.type === "wipeDevice"
						? { type: "deviceWiped" }
						: { type: "accountDeleted" },
				),
			};
		},
	);
	await runtime.open();

	assert.deepEqual(
		JSON.parse(await runtime.request_json("wipe-1", '{"type":"wipe"}')),
		{
			type: "succeeded",
			value: {
				type: "teardown",
				scope: { type: "device" },
				status: "incomplete",
				failures: ["hostCleanup"],
			},
		},
	);

	assert.deepEqual(
		JSON.parse(await runtime.request_json("wipe-2", '{"type":"wipe"}')),
		{
			type: "succeeded",
			value: {
				type: "teardown",
				scope: { type: "device" },
				status: "complete",
			},
		},
	);
	assert.deepEqual(spoolRequests, [
		{ type: "wipeDevice" },
		{ type: "wipeDevice" },
	]);

	await runtime.close();
	runtime.free();
});
