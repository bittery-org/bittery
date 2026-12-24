import { createRuntimeClient, type RuntimeStore } from "../src/client";
import { createWebClientRuntime } from "../src/web/composition";

type CaseOptions = {
	name: string;
	vaultType?: "personal" | "shared";
	/** What happens right after the Vault was accepted. */
	then?: "loseWorker" | "signOut";
	preCancel?: boolean;
	/** The name the Server has by now. Until the refresh, the list shows the Vault as it was created. */
	authorityName?: string;
};

declare global {
	var exerciseCreateVaultCase: (options: CaseOptions) => Promise<unknown>;
}

const makeComposition = () => {
	let worker: Worker | undefined;
	const composition = createWebClientRuntime({
		createWorker: () => {
			worker = new Worker("/create-vault-worker.js", { type: "module" });
			return worker;
		},
	});
	return Object.assign(composition, {
		crash() {
			worker?.terminate();
		},
	});
};

async function waitForObservation(
	predicate: (value: Record<string, unknown>) => boolean,
): Promise<Record<string, unknown>> {
	const deadline = Date.now() + 35_000;
	let value: Record<string, unknown> = {};
	while (Date.now() < deadline) {
		value = (await fetch("/create-vault-observation").then((response) =>
			response.json(),
		)) as Record<string, unknown>;
		if (predicate(value)) return value;
		await new Promise((resolve) => setTimeout(resolve, 20));
	}
	throw new Error(
		`create-Vault browser history timed out: ${JSON.stringify({ value, runtimeStatus: lastRuntimeStatus })}`,
	);
}

async function waitForProjection<T>(
	store: RuntimeStore<T>,
	predicate: (value: T) => boolean,
): Promise<T> {
	const release = store.subscribe(() => {});
	try {
		const deadline = Date.now() + 35_000;
		while (Date.now() < deadline) {
			const snapshot = store.getSnapshot();
			if (snapshot.state === "failed")
				throw new Error(`Runtime projection failed: ${snapshot.code}`);
			if (snapshot.state === "ready" && predicate(snapshot.value))
				return snapshot.value;
			await new Promise((resolve) => setTimeout(resolve, 20));
		}
		const observation = await fetch("/create-vault-observation").then(
			(response) => response.json(),
		);
		throw new Error(
			`retained receipt/current authority projection timed out: ${JSON.stringify(
				{
					state: store.getSnapshot().state,
					runtimeStatus: lastRuntimeStatus,
					routes: observation.routes,
				},
			)}`,
		);
	} finally {
		release();
	}
}

let lastRuntimeStatus: unknown;
async function openRuntime() {
	const composition = makeComposition();
	await composition.runtime.observe(
		`status-${crypto.randomUUID()}`,
		'{"type":"runtimeStatus","accountId":null}',
		(json) => {
			lastRuntimeStatus = JSON.parse(json);
		},
	);
	return composition;
}

Object.assign(globalThis, {
	async exerciseCreateVaultCase(options: CaseOptions): Promise<unknown> {
		let composition = await openRuntime();
		const cancellation = new AbortController();
		if (options.preCancel) cancellation.abort();
		let response: {
			type: string;
			value?: { operationId?: string; vaultId?: string };
		};
		try {
			const answer = await composition.runtime.request(
				`create-${options.name}`,
				JSON.stringify({
					type: "createVault",
					accountId: "account-1",
					name: options.name,
					vaultType: options.vaultType ?? "personal",
					icon: options.vaultType === "shared" ? "users" : "lock",
				}),
				{ signal: cancellation.signal },
			);
			response = JSON.parse(answer.json) as typeof response;
		} catch (error) {
			if (!options.preCancel) throw error;
			response = { type: "failed" };
		}
		if (options.preCancel) {
			const observation = await fetch("/create-vault-observation").then(
				(value) => value.json(),
			);
			await composition.runtime.request("wipe-cancelled", '{"type":"wipe"}');
			await composition.close();
			return { response, observation };
		}

		const operationId = response.value?.operationId ?? "";
		const vaultId = response.value?.vaultId ?? "";
		if (options.then === "loseWorker") {
			composition.crash();
			composition = await openRuntime();
		} else if (options.then === "signOut") {
			await composition.runtime.request(
				"sign-out-create-vault",
				'{"type":"signOut","accountId":"account-1"}',
			);
			await composition.close();
			composition = await openRuntime();
		}

		const client = createRuntimeClient({ transport: composition.runtime });
		const operations = await waitForProjection(
			client.operations("account-1"),
			(value) =>
				value.operations.some(
					(operation) =>
						operation.operationId === operationId &&
						operation.resolution !== "pending",
				),
		);
		const receipt = operations.operations.find(
			(operation) => operation.operationId === operationId,
		);
		// The fixture holds fresh Bootstrap until the browser has observed the real receipt.
		// This proves that receipt durability and current authority are separate transitions.
		await fetch("/allow-bootstrap", { method: "POST" });
		let authority: unknown;
		if (receipt?.resolution === "applied") {
			const catalog = await waitForProjection(
				client.writableVaults(),
				(value) =>
					value.vaults.some(
						(vault) =>
							vault.vaultId === vaultId &&
							vault.name === (options.authorityName ?? options.name),
					),
			);
			authority = catalog.vaults.find((vault) => vault.vaultId === vaultId);
		}
		const observation = await waitForObservation(
			(value) => value.completed === true,
		);
		await composition.runtime.request("wipe-finished", '{"type":"wipe"}');
		await composition.close();
		return { response, observation, receipt, authority };
	},
});
