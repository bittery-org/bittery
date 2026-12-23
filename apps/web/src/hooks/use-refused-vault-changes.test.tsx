import { afterEach, expect, mock, test } from "bun:test";
import { createRuntimeClient } from "@bittery/client-runtime/client";
import type { OperationProjection } from "@bittery/client-runtime/protocol";
import { RuntimeProvider } from "@bittery/client-runtime/react";
import { createFakeRuntimeTransport } from "@bittery/client-runtime/testing";
import { act } from "react";
import { createRoot } from "react-dom/client";

const failed = mock((_message: string) => {});
const ui = await import("@bittery/ui");
mock.module("@bittery/ui", () => ({ ...ui, toast: { error: failed } }));
mock.module("@/providers/i18n-provider", () => ({
	useI18n: () => ({
		m: new Proxy({}, { get: (_target, key) => () => String(key) }),
	}),
}));
const { useRefusedVaultChanges } = await import("./use-refused-vault-changes");

afterEach(() => failed.mockClear());

function Host() {
	useRefusedVaultChanges();
	return null;
}

async function mounted() {
	const transport = createFakeRuntimeTransport();
	const runtime = createRuntimeClient({ transport });
	const root = createRoot(document.createElement("div"));
	await act(async () =>
		root.render(
			<RuntimeProvider client={runtime}>
				<Host />
			</RuntimeProvider>,
		),
	);
	await act(async () => {
		runtime.selectAccount("account");
		transport.publish({
			type: "runtimeStatus",
			value: {
				accountId: null,
				closed: false,
				revision: "1",
				accounts: [
					{
						accountId: "account",
						access: "unlocked",
						failure: null,
						replicaRevision: "1",
						unlockCapabilities: {
							password: false,
							desktop: false,
							signIn: false,
						},
					},
				],
			},
		});
		await transport.settled();
	});
	let revision = 1;
	return {
		publish: (
			...operations: [
				OperationProjection["kind"],
				OperationProjection["resolution"],
			][]
		) =>
			act(async () => {
				revision += 1;
				transport.publish({
					type: "operations",
					value: {
						accountId: "account",
						replicaRevision: String(revision),
						operations: operations.map(([kind, resolution]) => ({
							operationId: kind,
							kind,
							resolution,
							attemptCount: null,
							importedCount: null,
							nextAttemptAtMs: null,
							rejectionCode: null,
						})),
					},
				});
				await transport.settled();
			}),
		close: async () => {
			await act(async () => root.unmount());
			await runtime.close();
		},
	};
}

test("a rename and a deletion the Server refuses later are both told, once", async () => {
	const { publish, close } = await mounted();
	await publish(["updateVault", "pending"], ["deleteVault", "pending"]);
	expect(failed).not.toHaveBeenCalled();

	await publish(["updateVault", "rejected"], ["deleteVault", "pending"]);
	await publish(["updateVault", "rejected"], ["deleteVault", "rejected"]);
	await publish(["updateVault", "rejected"], ["deleteVault", "rejected"]);
	expect(failed.mock.calls.map(([message]) => message)).toEqual([
		"vaults_refused_update",
		"vaults_refused_delete",
	]);
	await close();
});

test("an old refusal and a change that worked are no news", async () => {
	const { publish, close } = await mounted();
	await publish(["deleteVault", "rejected"], ["updateVault", "pending"]);
	await publish(["deleteVault", "rejected"], ["updateVault", "applied"]);
	expect(failed).not.toHaveBeenCalled();
	await close();
});
