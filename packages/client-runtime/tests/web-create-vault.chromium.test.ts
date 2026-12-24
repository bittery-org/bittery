import { afterAll, describe, expect, test } from "bun:test";
import type { BrowserContext } from "playwright";
import {
	type HeadlessBrowser,
	launchHeadlessChromium,
} from "./support/chromium";

const servers: Array<ReturnType<typeof Bun.serve>> = [];
// A case replaces its release callbacks, so an earlier case's held response can stay pending.
// Bun's `server.stop(true)` waits for every pending handler; teardown releases them all first.
const heldFixtureResponses = new Set<() => void>();
// Bun's repeated child-process DevTools pipe teardown can disconnect a later launch.
// Share only the browser process; every history keeps its own Worker and storage context.
let browserTask: Promise<HeadlessBrowser> | undefined;
function acceptanceBrowser() {
	browserTask ??= launchHeadlessChromium();
	return browserTask;
}
afterAll(async () => {
	try {
		await (await browserTask)?.close();
	} finally {
		for (const release of heldFixtureResponses) release();
		await Promise.all(servers.map((server) => server.stop(true)));
	}
	// Closing the shared browser and ~40 fixture servers can outlast Bun's 5 s default on a busy host.
}, 30_000);

type Mode =
	"success" | "lossBefore" | "lossAfter" | "laterAuthority" | "rejection";

type RejectionCode = "vault_id_conflict" | "team_membership_required";

type ServerState = {
	mode: Mode;
	routes: string[];
	sync: { opened: number; cancelled: number; changes: number };
	notifySync?: () => void;
	requireFullRefresh?: boolean;
	completed: boolean;
	holdBootstrap?: boolean;
	vaultUserId?: string;
	rejected: boolean;
	putAttempts: number;
	putEffects: number;
	networkFailures: number;
	rejectionCode?: RejectionCode;
	vault?: Record<string, unknown>;
	encryptedVaultKey?: string;
	outcome?: Record<string, unknown>;
	importedItems?: Array<Record<string, unknown>>;
	importOutcome?: Record<string, unknown>;
	importDecisions?: Record<
		string,
		{ body: string; outcome: Record<string, unknown> }
	>;
	importRejectAfter?: number;
	importRequestIds?: string[];
	importUsers?: string[];
	importAttempts?: number;
	importEffects?: number;
	importBodies?: string[];
};

function freshState(mode: Mode): ServerState {
	return {
		mode,
		routes: [],
		sync: { opened: 0, cancelled: 0, changes: 0 },
		completed: false,
		rejected: false,
		putAttempts: 0,
		putEffects: 0,
		networkFailures: 0,
	};
}

// These histories seed authority directly and exercise foreground Operations. Background
// Sync stays connected with no remote hints. Current authority refresh is served explicitly below.
function joinedSyncResponse(
	request: Request,
	state: ServerState,
): Response | undefined {
	if (request.method !== "GET") return undefined;
	const path = new URL(request.url).pathname;
	const headers = { "access-control-allow-origin": "*" };
	if (path === "/api/v1/sync/changes") {
		state.sync.changes += 1;
		const requiresFullRefresh = state.requireFullRefresh ?? false;
		state.requireFullRefresh = false;
		return Response.json(
			{ events: [], cursor: null, hasMore: false, requiresFullRefresh },
			{ headers },
		);
	}
	if (path !== "/api/v1/sync/events") return undefined;
	state.sync.opened += 1;
	let retire = () => {};
	const body = new ReadableStream<Uint8Array>({
		start(controller) {
			let active = true;
			const hint = () => {
				if (active)
					controller.enqueue(
						new TextEncoder().encode("event: sync\ndata: {}\n\n"),
					);
			};
			state.notifySync = hint;
			const abort = () => {
				retire();
				controller.close();
			};
			retire = () => {
				if (!active) return;
				active = false;
				if (state.notifySync === hint) state.notifySync = undefined;
				state.sync.cancelled += 1;
				request.signal.removeEventListener("abort", abort);
			};
			controller.enqueue(
				new TextEncoder().encode("event: connected\ndata: {}\n\n"),
			);
			request.signal.addEventListener("abort", abort, { once: true });
			if (request.signal.aborted) abort();
		},
		cancel() {
			retire();
		},
	});
	return new Response(body, {
		headers: { ...headers, "content-type": "text/event-stream" },
	});
}

test("joined Sync fixture holds its stream until cancellation and serves only explicit routes", async () => {
	for (const cancellation of ["reader", "request"] as const) {
		const state = freshState("success");
		const abort = new AbortController();
		const response = joinedSyncResponse(
			new Request("http://joined.test/api/v1/sync/events", {
				signal: abort.signal,
			}),
			state,
		);
		expect(response?.headers.get("content-type")).toBe("text/event-stream");
		const reader = response?.body?.getReader();
		if (!reader) throw new Error("fixture must supply a streaming body");
		expect(new TextDecoder().decode((await reader.read()).value)).toBe(
			"event: connected\ndata: {}\n\n",
		);
		let settled = false;
		const pending = reader.read().then((value) => {
			settled = true;
			return value;
		});
		await Promise.resolve();
		expect(settled).toBe(false);
		if (cancellation === "reader") await reader.cancel();
		else abort.abort();
		expect((await pending).done).toBe(true);
		await reader.cancel();
		abort.abort();
		expect(state.sync).toEqual({ opened: 1, cancelled: 1, changes: 0 });
		const changes = joinedSyncResponse(
			new Request("http://joined.test/api/v1/sync/changes?sinceId=seed"),
			state,
		);
		expect(await changes?.json()).toEqual({
			events: [],
			cursor: null,
			hasMore: false,
			requiresFullRefresh: false,
		});
		expect(state.sync.changes).toBe(1);
		for (const [path, method] of [
			["events", "POST"],
			["changes", "POST"],
			["unexpected", "GET"],
		]) {
			expect(
				joinedSyncResponse(
					new Request(`http://joined.test/api/v1/sync/${path}`, { method }),
					state,
				),
			).toBeUndefined();
		}
		expect(state.routes).toEqual([]);
	}
});

describe("create-Vault joined production path in actual Chromium", () => {
	test("covers Vault lifecycle and real-Core Import mapping, replay, and independent batch outcomes", async () => {
		const [harnessBuild, workerBuild, importHarnessBuild] = await Promise.all([
			Bun.build({
				entrypoints: [
					new URL("./web-create-vault-chromium-harness.ts", import.meta.url)
						.pathname,
				],
				target: "browser",
				format: "esm",
			}),
			Bun.build({
				entrypoints: [
					new URL("./web-create-vault-worker.ts", import.meta.url).pathname,
				],
				target: "browser",
				format: "esm",
			}),
			Bun.build({
				entrypoints: [
					new URL(
						"./web-create-vault-import-chromium-harness.tsx",
						import.meta.url,
					).pathname,
				],
				target: "browser",
				format: "esm",
				plugins: [
					{
						name: "joined-import-host-boundaries",
						setup(build) {
							for (const [filter, path] of [
								[/^@\/lib\/import$/, "import-provider"],
								[/^@\/providers\/i18n-provider$/, "i18n"],
							] as const) {
								build.onResolve({ filter }, () => ({
									path,
									namespace: "joined-import",
								}));
							}
							build.onLoad(
								{ filter: /.*/, namespace: "joined-import" },
								({ path }) => ({
									loader: "js",
									contents: joinedImportModule(path),
								}),
							);
						},
					},
				],
			}),
		]);
		expect(harnessBuild.success).toBe(true);
		expect(workerBuild.success).toBe(true);
		expect(importHarnessBuild.success).toBe(true);
		const bindingsRoot = process.env.BITTERY_TEST_BINDINGS_ROOT;
		if (bindingsRoot === undefined)
			throw new Error("joined create-Vault generated bindings are unavailable");
		const harnessScript = await harnessBuild.outputs[0].text();
		const workerScript = await workerBuild.outputs[0].text();
		const importHarnessScript = await importHarnessBuild.outputs[0].text();
		const realCoreBindings = await Bun.file(`${bindingsRoot}/index.js`).text();
		const realCoreWasm = await Bun.file(
			`${bindingsRoot}/index_bg.wasm`,
		).arrayBuffer();
		let state = freshState("success");
		let releaseBootstrap: (() => void) | undefined;
		let snapshotNumber = 0;
		let invalidPolicyAuthorization = false;
		const snapshots = new Map<
			string,
			{
				userId: string;
				vaults: Record<string, unknown>[];
				items: Record<string, unknown>[];
			}
		>();
		const json = (value: unknown, init: ResponseInit = {}) =>
			Response.json(value, {
				...init,
				headers: { "access-control-allow-origin": "*", ...init.headers },
			});
		const networkFailure = () => {
			state.networkFailures += 1;
			return new Response(null, {
				headers: {
					"access-control-allow-origin": "*",
					"x-bittery-test-network-failure": "1",
				},
			});
		};
		const server = Bun.serve({
			port: 0,
			// The intentional held SSE response ends through Runtime cancellation or teardown.
			idleTimeout: 0,
			async fetch(request) {
				const url = new URL(request.url);
				const userId =
					request.headers.get("authorization") ===
					"Bearer joined-second-session-token"
						? "user-2"
						: "user-1";
				const cors = {
					"access-control-allow-origin": "*",
					"access-control-allow-methods": "GET,POST,PUT,DELETE,OPTIONS",
					"access-control-allow-headers": "*",
				};
				if (request.method === "OPTIONS")
					return new Response(null, { headers: cors });
				if (url.pathname === "/harness.js")
					return new Response(harnessScript, {
						headers: { "content-type": "text/javascript" },
					});
				if (url.pathname === "/create-vault-worker.js")
					return new Response(workerScript, {
						headers: { "content-type": "text/javascript" },
					});
				if (url.pathname === "/import-harness.js")
					return new Response(importHarnessScript, {
						headers: { "content-type": "text/javascript" },
					});
				if (url.pathname === "/real-core-bindings.js")
					return new Response(realCoreBindings, {
						headers: { "content-type": "text/javascript" },
					});
				if (url.pathname === "/real-core.wasm")
					return new Response(realCoreWasm, {
						headers: { "content-type": "application/wasm" },
					});
				if (url.pathname === "/create-vault-observation") return json(state);
				if (url.pathname === "/allow-bootstrap" && request.method === "POST") {
					state.holdBootstrap = false;
					releaseBootstrap?.();
					releaseBootstrap = undefined;
					return json({ released: true });
				}
				if (
					url.pathname === "/api/v1/travel-mode" &&
					request.method === "GET"
				) {
					const authorization = request.headers.get("authorization");
					if (
						authorization !== "Bearer joined-session-token" &&
						authorization !== "Bearer joined-second-session-token"
					) {
						invalidPolicyAuthorization = true;
						return json({}, { status: 401 });
					}
					state.routes.push("travel-policy");
					return json({
						enabled: false,
						enabledAt: null,
						hiddenVaultIds: [],
						updatedAt: "2023-11-14T22:13:20Z",
					});
				}
				if (
					url.pathname === "/api/v1/sync/bootstrap" &&
					request.method === "GET"
				) {
					if (state.holdBootstrap)
						await new Promise<void>((resolve) => {
							heldFixtureResponses.add(resolve);
							releaseBootstrap = resolve;
						});
					const phase = url.searchParams.get("phase");
					if (phase !== "vaults" && phase !== "items")
						return json({}, { status: 400 });
					let watermark = url.searchParams.get("syncCursor");
					if (watermark === null) {
						if (phase !== "vaults" || url.searchParams.has("cursor"))
							return json({}, { status: 400 });
						watermark = `snapshot-${++snapshotNumber}`;
						snapshots.set(watermark, {
							userId,
							vaults:
								state.vault !== undefined && state.vaultUserId === userId
									? [
											{
												id: state.vault.id,
												name: state.vault.name,
												vaultType: state.vault.vaultType,
												icon: state.vault.icon,
												imageUrl: state.vault.imageUrl,
												role: state.vault.userRole,
												encryptedVaultKey: state.encryptedVaultKey,
												keyVersion: 1,
												keyRotationDue: false,
												members: [],
												formerMembers: [],
											},
										]
									: [],
							items: structuredClone(
								(state.importedItems ?? [])
									.filter((item) => item.encryptedByUserId === userId)
									.map((item) => ({
										...item,
										attachments: [],
										inVaultSince: item.createdAt,
									})),
							),
						});
					}
					const snapshot = snapshots.get(watermark);
					if (snapshot === undefined || snapshot.userId !== userId)
						return json({}, { status: 400 });
					const cursor = url.searchParams.get("cursor") ?? "0";
					if (!/^[0-9]+$/.test(cursor)) return json({}, { status: 400 });
					const start = Number(cursor);
					const rows = snapshot[phase];
					const next = start + 2;
					const hasMore = next < rows.length;
					state.routes.push(`bootstrap-${phase}`);
					if (phase === "items" && !hasMore) state.completed = true;
					return json({
						phase,
						[phase]: rows.slice(start, next),
						hasMore,
						nextCursor: hasMore ? String(next) : null,
						syncCursor: { id: watermark },
					});
				}
				const syncResponse = joinedSyncResponse(request, state);
				if (syncResponse) return syncResponse;

				const importMatch = url.pathname.match(
					/^\/api\/v1\/vaults\/([^/]+)\/item-imports$/,
				);
				if (importMatch && request.method === "POST") {
					state.routes.push("import");
					state.importAttempts = (state.importAttempts ?? 0) + 1;
					const bytes = await request.text();
					state.importBodies ??= [];
					state.importBodies.push(bytes);
					const operationId = request.headers.get("idempotency-key") ?? "";
					state.importRequestIds ??= [];
					state.importRequestIds.push(operationId);
					state.importUsers ??= [];
					state.importUsers.push(userId);
					state.importDecisions ??= {};
					const retained = state.importDecisions[operationId];
					if (retained)
						return retained.body === bytes
							? json(retained.outcome)
							: json(
									{ error: { code: "OPERATION_ID_REUSED" } },
									{ status: 409 },
								);
					if (
						state.importRejectAfter !== undefined &&
						(state.importEffects ?? 0) >= state.importRejectAfter
					) {
						// Model permission loss between independently accepted batches. Retain
						// this decision without adding any of the rejected batch's Items.
						const outcome = {
							kind: "import_items",
							operationId,
							result: { status: "rejected", code: "vault_read_only" },
						};
						state.importDecisions[operationId] = { body: bytes, outcome };
						return json(outcome);
					}
					state.importEffects = (state.importEffects ?? 0) + 1;
					const body = JSON.parse(bytes) as {
						items: Array<Record<string, unknown>>;
					};
					state.importedItems = [
						...(state.importedItems ?? []),
						...body.items.map(({ itemId, ...item }) => ({
							...item,
							id: itemId,
							vaultId: importMatch[1],
							version: 1,
							encryptedByUserId: userId,
							lastModifiedBy: userId,
							encryptionVersion: 1,
							createdAt: "2026-09-01T00:00:00Z",
							updatedAt: "2026-09-01T00:00:00Z",
							deletedAt: null,
						})),
					];
					state.importOutcome = {
						kind: "import_items",
						operationId: request.headers.get("idempotency-key"),
						result: {
							status: "applied",
							vaultId: importMatch[1],
							importedCount: body.items.length,
						},
					};
					state.importDecisions[operationId] = {
						body: bytes,
						outcome: state.importOutcome,
					};
					// Drop the applied reply. Runtime must learn the durable outcome without another effect.
					return networkFailure();
				}

				const operation = url.pathname.match(
					/^\/api\/v1\/operations\/([^/]+)$/,
				);
				if (operation && request.method === "GET") {
					state.routes.push("lookup");
					if (state.importDecisions?.[operation[1]])
						return json(state.importDecisions[operation[1]].outcome);
					return state.outcome?.operationId !== operation[1]
						? json({}, { status: 404 })
						: json(state.outcome);
				}
				const vaultMatch = url.pathname.match(/^\/api\/v1\/vaults\/([^/]+)$/);
				if (vaultMatch && request.method === "PUT") {
					state.routes.push("put");
					state.putAttempts += 1;
					if (state.mode === "lossBefore" && state.putAttempts === 1)
						return networkFailure();
					if (state.outcome !== undefined) return json(state.outcome);
					const body = (await request.json()) as Record<string, unknown>;
					state.putEffects += 1;
					if (state.mode !== "rejection") {
						state.vaultUserId = userId;
						state.encryptedVaultKey = String(body.encryptedVaultKey);
						state.vault = {
							id: vaultMatch[1],
							name: body.name,
							vaultType: body.vaultType === "shared" ? "team" : body.vaultType,
							icon: body.icon,
							imageUrl: null,
							userRole: "owner",
							itemCount: "0",
							memberCount: "1",
							createdAt: "2026-09-01T00:00:00Z",
						};
					}
					state.outcome = {
						kind: "create_vault",
						operationId: request.headers.get("idempotency-key"),
						result:
							state.mode === "rejection"
								? { status: "rejected", code: state.rejectionCode }
								: { status: "applied", vaultId: vaultMatch[1] },
					};
					state.rejected = state.mode === "rejection";
					if (state.rejected) state.completed = true;
					if (state.mode === "laterAuthority" && state.vault !== undefined) {
						state.vault.name = "Renamed after creation";
						state.vault.vaultType = "team";
					}
					if (
						(state.mode === "lossAfter" || state.mode === "laterAuthority") &&
						state.putAttempts === 1
					)
						return networkFailure();
					return json(state.outcome);
				}
				if (url.pathname.startsWith("/api/"))
					state.routes.push(`unhandled:${request.method}:${url.pathname}`);
				if (url.pathname === "/import")
					return new Response(
						'<script type="module" src="/import-harness.js"></script>',
						{ headers: { "content-type": "text/html" } },
					);
				return new Response(
					'<script type="module" src="/harness.js"></script>',
					{
						headers: { "content-type": "text/html" },
					},
				);
			},
		});
		servers.push(server);
		const browser = await acceptanceBrowser();
		const contexts: BrowserContext[] = [];
		const newPage = async () => {
			const page = await browser.newPage();
			contexts.push(page.context());
			return page;
		};
		try {
			const page = await newPage();
			await page.goto(`http://127.0.0.1:${server.port}/`);
			await page.waitForFunction(() => "exerciseCreateVaultCase" in globalThis);
			const run = async (
				mode: Mode,
				options: Parameters<typeof globalThis.exerciseCreateVaultCase>[0],
				rejectionCode?: RejectionCode,
			) => {
				state = freshState(mode);
				state.holdBootstrap = true;
				releaseBootstrap = undefined;
				state.rejectionCode = rejectionCode;
				return (await page.evaluate(
					async (input) => globalThis.exerciseCreateVaultCase(input),
					options,
				)) as {
					response: {
						type: string;
						value?: { type?: string; operationId?: string; vaultId?: string };
					};
					observation: ServerState;
					receipt?: { operationId: string; resolution: string };
					authority?: { vaultId: string; name: string; vaultType: string };
				};
			};

			for (const [name, vaultType] of [
				["Browser Personal", "personal"],
				["Browser Team", "shared"],
			] as const) {
				const result = await run("success", { name, vaultType });
				expect(result.response).toMatchObject({
					type: "succeeded",
					value: { type: "vaultCreationAccepted" },
				});
				expect(result.observation.vault?.name).toBe(name);
				expect(result.receipt).toMatchObject({
					operationId: result.response.value?.operationId,
					resolution: "applied",
				});
				expect(result.authority).toMatchObject({
					vaultId: result.response.value?.vaultId,
					name,
				});
			}

			for (const mode of ["lossBefore", "lossAfter"] as const) {
				const loss = await run(mode, { name: mode });
				expect(loss.observation.completed).toBe(true);
				expect(loss.observation.networkFailures).toBe(1);
				expect(loss.observation.outcome).toEqual({
					kind: "create_vault",
					operationId: loss.response.value?.operationId,
					result: {
						status: "applied",
						vaultId: loss.response.value?.vaultId,
					},
				});
				expect(loss.observation.putAttempts).toBe(2);
				expect(
					loss.observation.routes.filter(
						(route) => route === "bootstrap-vaults",
					),
				).toHaveLength(1);
				expect(
					loss.observation.routes.filter(
						(route) => route === "bootstrap-items",
					),
				).toHaveLength(1);
				expect(loss.observation.putEffects).toBe(1);
			}

			const later = await run("laterAuthority", {
				name: "Original creation name",
				authorityName: "Renamed after creation",
			});
			expect(later.receipt).toMatchObject({
				operationId: later.response.value?.operationId,
				resolution: "applied",
			});
			expect(later.authority).toMatchObject({
				vaultId: later.response.value?.vaultId,
				name: "Renamed after creation",
				vaultType: "team",
			});
			expect(later.observation.putAttempts).toBe(2);
			expect(later.observation.putEffects).toBe(1);

			// The first PUT gets no answer, so the work is still open when its owner goes away.
			for (const then of ["loseWorker", "signOut"] as const) {
				const resumed = await run("lossBefore", {
					name: `After ${then}`,
					then,
				});
				expect(resumed.receipt?.resolution).toBe("applied");
				expect(resumed.observation.putEffects).toBe(1);
			}

			const cancelled = await run("success", {
				name: "Cancelled",
				preCancel: true,
			});
			expect(cancelled.response.type).toBe("failed");
			expect(cancelled.observation.routes).toEqual([]);

			const rejected = await run(
				"rejection",
				{ name: "Rejected", vaultType: "shared" },
				"team_membership_required",
			);
			expect(rejected.receipt?.resolution).toBe("rejected");
			expect(rejected.authority).toBeUndefined();
			expect(rejected.observation.putEffects).toBe(1);

			state = freshState("success");
			state.holdBootstrap = true;
			const importPage = await newPage();
			await importPage.goto(`http://127.0.0.1:${server.port}/import`);
			await importPage.waitForFunction(
				() => "exerciseJoinedRuntimeImportDefault" in globalThis,
			);
			const pendingImport = importPage
				.evaluate(() => globalThis.exerciseJoinedRuntimeImportDefault())
				.then(
					(value) => ({ value }),
					(error: unknown) => ({ error }),
				);
			await waitForServerState(server.port, (value) => value.putEffects === 1);
			await importPage.evaluate(async () => {
				const store = globalThis.__joinedRuntimeClient.operations("account-1");
				await new Promise<void>((resolve, reject) => {
					let release = () => {};
					const deadline = setTimeout(() => {
						release();
						reject(new Error("Import target receipt was not projected"));
					}, 35_000);
					const read = () => {
						const snapshot = store.getSnapshot();
						if (
							snapshot.state === "ready" &&
							snapshot.value.operations.some(
								(operation) => operation.resolution === "applied",
							)
						) {
							clearTimeout(deadline);
							release();
							resolve();
						}
					};
					release = store.subscribe(read);
					read();
				});
			});
			// Let the actual React continuation attempt its next step while the fresh authority
			// exchange remains held. Receipt projection alone must not force a premature batch.
			await importPage.evaluate(
				() =>
					new Promise<void>((resolve) => {
						requestAnimationFrame(() => requestAnimationFrame(() => resolve()));
					}),
			);
			expect(state.importAttempts ?? 0).toBe(0);
			await fetch(`http://127.0.0.1:${server.port}/allow-bootstrap`, {
				method: "POST",
			});
			const settledImport = await pendingImport;
			if ("error" in settledImport) throw settledImport.error;
			const imported = settledImport.value;
			const acceptedTarget = imported.beforeRemount.targetVaultId;
			expect(acceptedTarget).toMatch(/^[0-9a-f-]{36}$/);
			expect(imported.beforeRemount.stage).toBe("completed");
			expect(imported.beforeRemount.error).toBeNull();
			expect(imported.beforeRemount.summary).toMatchObject({
				importedCount: 5,
				skippedCount: 0,
				createdVaultCount: 1,
				failedVaultCount: 0,
			});
			expect(imported.afterRemount).toEqual({
				stage: "idle",
				error: null,
				summary: null,
				targetVaultId: null,
			});
			expect(imported.items).toHaveLength(5);
			expect(
				imported.items
					.map((item: { data: { category: string } }) => item.data.category)
					.sort(),
			).toEqual([
				"authenticator",
				"credit-card",
				"identity",
				"login",
				"secure-note",
			]);
			expect(
				imported.items.filter((item: { favorite: boolean }) => item.favorite),
			).toHaveLength(1);

			const importObservation = await waitForServerState(
				server.port,
				(value) => value.completed,
			);
			expect(importObservation.vault?.id).toBe(acceptedTarget);
			expect(importObservation.routes).toContain("put");
			expect(importObservation.importAttempts).toBe(2);
			expect(importObservation.importEffects).toBe(1);
			expect(importObservation.importBodies?.[1]).toBe(
				importObservation.importBodies?.[0],
			);
			expect(importObservation.networkFailures).toBe(1);
			expect(
				importObservation.routes.filter((route) => route === "bootstrap-items"),
			).toHaveLength(4);
			expect(importObservation.routes).not.toContain("item-authority");

			await importPage.close();
			for (const scenario of [
				"existing",
				"later-rejection",
				"multi-account",
			] as const) {
				state = freshState("success");
				if (scenario === "later-rejection") state.importRejectAfter = 1;
				const scenarioPage = await newPage();
				await scenarioPage.goto(
					`http://127.0.0.1:${server.port}/import${scenario === "multi-account" ? "?secondAccount=1" : ""}`,
				);
				await scenarioPage.waitForFunction(
					() => "exerciseJoinedRuntimeImportDefault" in globalThis,
				);
				const result = (await scenarioPage.evaluate(
					(selected) => globalThis.exerciseJoinedRuntimeImportDefault(selected),
					scenario,
				)) as typeof imported;
				const expectedCount = scenario === "later-rejection" ? 200 : 5;
				expect(result.beforeRemount.stage).toBe("completed");
				expect(result.beforeRemount.error).toBeNull();
				expect(result.beforeRemount.summary).toMatchObject({
					importedCount: expectedCount,
					skippedCount: scenario === "later-rejection" ? 1 : 0,
					createdVaultCount: scenario === "later-rejection" ? 1 : 0,
					failedVaultCount: scenario === "later-rejection" ? 1 : 0,
				});
				expect(result.items).toHaveLength(expectedCount);
				expect(
					new Set(
						result.items.map(
							(item: { data: { category: string } }) => item.data.category,
						),
					).size,
				).toBe(5);
				expect(
					result.items.filter((item: { favorite: boolean }) => item.favorite),
				).toHaveLength(1);
				expect(state.putEffects).toBe(1);
				expect(state.importEffects).toBe(1);
				expect(state.importedItems).toHaveLength(expectedCount);
				const decisions = Object.values(state.importDecisions ?? {});
				expect(decisions).toHaveLength(scenario === "later-rejection" ? 2 : 1);
				if (scenario !== "later-rejection")
					expect(result.beforeRemount.targetVaultId).toBe(
						result.existingVaultId,
					);
				else {
					expect(result.beforeRemount.summary?.failedVaults).toMatchObject([
						{ itemCount: 1 },
					]);
					expect(
						decisions.map(({ body }) => JSON.parse(body).items.length),
					).toEqual([200, 1]);
					expect(decisions[1].outcome).toMatchObject({
						result: { status: "rejected", code: "vault_read_only" },
					});
					// What the refused batch held is still there for the person.
					expect(result.unsaved).toMatchObject([
						{ kind: "importItems", hasContent: true, items: [{}] },
					]);
					expect(result.operations.state).toBe("ready");
					expect(
						result.operations.value.operations
							.filter(
								(operation: { kind: string }) =>
									operation.kind === "importItems",
							)
							.map(
								(operation: {
									resolution: string;
									importedCount: number | null;
								}) => ({
									resolution: operation.resolution,
									importedCount: operation.importedCount,
								}),
							)
							.sort(
								(left: { resolution: string }, right: { resolution: string }) =>
									left.resolution.localeCompare(right.resolution),
							),
					).toEqual([
						{ resolution: "applied", importedCount: 200 },
						{ resolution: "rejected", importedCount: null },
					]);
				}
				if (scenario === "multi-account") {
					expect(new Set(state.importUsers)).toEqual(new Set(["user-2"]));
					expect(
						result.items.every(
							(item: { accountId: string }) => item.accountId === "account-2",
						),
					).toBe(true);
					expect(result.activeAccountId).toBe("account-1");
					expect(result.activeAccountUnchanged).toBe(true);
				}
				await scenarioPage.close();
			}
			expect(invalidPolicyAuthorization).toBe(false);
		} finally {
			await Promise.all(contexts.map((context) => context.close()));
		}
	}, 120_000);
});

function joinedImportModule(path: string): string {
	switch (path) {
		case "import-provider":
			return `
				export class ImportProviderError extends Error {}
				export const getImportProvider = (id) => id === "chrome" ? ({
					id: "chrome", title: "Chrome", canParse: () => true,
					parse: (file) => globalThis.__runtimeImportParse(file),
					toDecryptedItemData: item => item,
				}) : null;
			`;
		case "i18n":
			return `export const useI18n = () => ({ m: {
				vaults_import_source_vault_no_folder: () => "No folder",
				vaults_import_source_vault_chrome_passwords: () => "Chrome passwords",
				vaults_import_source_vault_no_group: () => "No group",
			} });`;
		default:
			throw new Error(`unknown joined Import module: ${path}`);
	}
}

async function waitForServerState(
	port: number,
	predicate: (value: ServerState) => boolean,
): Promise<ServerState> {
	const deadline = Date.now() + 35_000;
	let value = freshState("success");
	while (Date.now() < deadline) {
		value = (await fetch(
			`http://127.0.0.1:${port}/create-vault-observation`,
		).then((response) => response.json())) as ServerState;
		if (predicate(value)) return value;
		await new Promise((resolve) => setTimeout(resolve, 20));
	}
	throw new Error(
		`joined Import create-Vault timed out: ${JSON.stringify(value)}`,
	);
}
