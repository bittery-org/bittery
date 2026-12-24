import type {
	ItemProjection,
	ItemsProjection,
	OperationsProjection,
	UnsavedChange,
} from "@bittery/client-runtime/protocol";
import { type ImportReport, ImportRun } from "../../app/src/import/import-run";
import {
	createRuntimeClient,
	type ImportItemDraft,
	type RuntimeStore,
} from "../src/client";
import { createWebClientRuntime } from "../src/web/composition";

export type JoinedImportScenario =
	"new" | "existing" | "later-rejection" | "multi-account";
export interface JoinedImportResult {
	scenario: JoinedImportScenario;
	existingVaultId: string | null;
	targetAccountId: string;
	activeAccountId: string | null;
	activeAccountUnchanged: boolean;
	sourceBefore: { items: ItemProjection[]; operations: OperationsProjection };
	sourceAfter: { items: ItemProjection[]; operations: OperationsProjection };
	operations: { state: "ready"; value: OperationsProjection };
	items: ItemProjection[];
	unsaved: UnsavedChange[];
	report: ImportReport;
	targetVaultId: string;
}

declare global {
	var __joinedRuntimeClient: ReturnType<typeof createRuntimeClient>;
	var exerciseJoinedRuntimeImportDefault: (
		scenario?: JoinedImportScenario,
	) => Promise<JoinedImportResult>;
}

const workerUrl = new URL("/create-vault-worker.js", location.href);
if (new URL(location.href).searchParams.get("secondAccount") === "1")
	workerUrl.searchParams.set("secondAccount", "1");
const composition = createWebClientRuntime({
	createWorker: () => new Worker(workerUrl, { type: "module" }),
});
const runtimeClient = createRuntimeClient({
	transport: composition.runtime,
});
globalThis.__joinedRuntimeClient = runtimeClient;

function drafts(count: number): ImportItemDraft[] {
	const data = [
		{ category: "login" },
		{ category: "secure-note", note: "secret note" },
		{ category: "credit-card" },
		{ category: "identity" },
		{ category: "authenticator", totpSecret: "JBSWY3DPEHPK3PXP" },
	] as const;
	return Array.from({ length: count }, (_, index) => {
		const { category, ...rest } = data[index % data.length] ?? data[0];
		return {
			draft: { category, data: { title: `Imported ${index}`, ...rest } },
			favorite: index === 0,
		} as ImportItemDraft;
	});
}
async function paint(): Promise<void> {
	await new Promise<void>((resolve) => requestAnimationFrame(() => resolve()));
}
async function waitUntil(
	predicate: () => boolean,
	message: string,
): Promise<void> {
	for (let attempt = 0; attempt < 600; attempt++) {
		if (predicate()) return;
		await paint();
	}
	throw new Error(message);
}
async function readProjection<T>(
	store: RuntimeStore<T>,
	predicate: (value: T) => boolean = () => true,
): Promise<T> {
	const release = store.subscribe(() => {});
	try {
		let value: T | undefined;
		await waitUntil(() => {
			const snapshot = store.getSnapshot();
			if (snapshot.state === "failed")
				throw new Error(`Runtime projection failed: ${snapshot.code}`);
			if (snapshot.state !== "ready" || !predicate(snapshot.value))
				return false;
			value = snapshot.value;
			return true;
		}, "Runtime projection did not reach the expected authority").catch(
			async (error: unknown) => {
				const observation = await fetch("/create-vault-observation").then(
					(response) => response.json(),
				);
				throw new Error(
					`${String(error)}: ${JSON.stringify({ projection: store.getSnapshot(), routes: observation.routes })}`,
				);
			},
		);
		if (value === undefined) throw new Error("Runtime projection was empty");
		return value;
	} finally {
		release();
	}
}
async function sourceSnapshot() {
	return {
		items: (await readProjection(runtimeClient.items("account-1"))).items,
		operations: await readProjection(runtimeClient.operations("account-1")),
	};
}

Object.assign(globalThis, {
	async exerciseJoinedRuntimeImportDefault(
		scenario: JoinedImportScenario = "new",
	): Promise<JoinedImportResult> {
		const count = scenario === "later-rejection" ? 201 : 5;
		const targetAccountId =
			scenario === "multi-account" ? "account-2" : "account-1";
		const release = runtimeClient.session().subscribe(() => {});
		try {
			// With multiple installed Accounts, the Runtime intentionally makes no implicit selection.
			runtimeClient.selectAccount("account-1");
			await waitUntil(() => {
				const session = runtimeClient.session().getSnapshot();
				return (
					session.state === "unlocked" &&
					session.accounts.some(
						(account) =>
							account.accountId === targetAccountId &&
							account.access === "unlocked",
					)
				);
			}, "Seeded Runtime Accounts did not unlock");
			const sourceBefore = await sourceSnapshot();
			let existingVaultId: string | null = null;
			if (scenario === "existing" || scenario === "multi-account") {
				const accepted = await runtimeClient.createVault({
					accountId: targetAccountId,
					name: "Existing target",
					vaultType: "personal",
					icon: "lock",
				});
				existingVaultId = accepted.vaultId;
				await readProjection(runtimeClient.writableVaults(), (catalog) =>
					catalog.vaults.some(
						(vault) =>
							vault.vaultId === existingVaultId &&
							vault.accountId === targetAccountId,
					),
				);
			}
			const report = await new ImportRun(runtimeClient, targetAccountId, [
				{
					name: "Imported default",
					vaultId: existingVaultId,
					items: drafts(count),
				},
			]).go(new AbortController().signal, () => {});
			if (report === null) throw new Error("Nobody held the import");
			const expectedCount = scenario === "later-rejection" ? 200 : 5;
			const savedItems = (value: ItemsProjection) =>
				value.items.filter(
					(item) =>
						item.data?.data.title.startsWith("Imported") && !item.unsaved,
				);
			const itemProjection = await readProjection(
				runtimeClient.items(targetAccountId),
				(value) => savedItems(value).length === expectedCount,
			);
			const items = savedItems(itemProjection);
			const operations = await readProjection(
				runtimeClient.operations(targetAccountId),
			);
			const sourceAfter = await sourceSnapshot();
			const activeAccountId = runtimeClient.session().getSnapshot().accountId;
			return {
				scenario,
				existingVaultId,
				unsaved: itemProjection.unsaved ?? [],
				targetAccountId,
				activeAccountId,
				activeAccountUnchanged:
					activeAccountId === "account-1" &&
					JSON.stringify(sourceBefore) === JSON.stringify(sourceAfter),
				sourceBefore,
				sourceAfter,
				operations: { state: "ready", value: operations },
				items,
				report,
				targetVaultId: items[0]?.vaultId ?? "",
			};
		} finally {
			release();
			await composition.runtime.request("wipe-import", '{"type":"wipe"}');
			await composition.close();
		}
	},
});
