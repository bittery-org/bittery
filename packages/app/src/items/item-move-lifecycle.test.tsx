import { expect, mock, test } from "bun:test";
import { createRuntimeClient } from "@bittery/client-runtime/client";
import type { ItemsProjection } from "@bittery/client-runtime/protocol";
import { RuntimeProvider } from "@bittery/client-runtime/react";
import { createFakeRuntimeTransport } from "@bittery/client-runtime/testing";
import { I18nProvider } from "@bittery/i18n/react/browser";
import {
	act,
	cleanup,
	fireEvent,
	render,
	screen,
} from "@testing-library/react";

const navigate = mock((_options: unknown) => {});
const said = mock((_text: string) => {});
const errors = mock((_text: string) => {});
const router = {
	history: {
		block: () => () => {},
		location: { search: "", state: {} },
	},
};
mock.module("@tanstack/react-router", () => ({
	useNavigate: () => navigate,
	useParams: () => ({ vaultId: "source" }),
	useSearch: ({ select }: { select: (search: object) => unknown }) =>
		select({ itemId: "item" }),
	useRouter: () => router,
}));
const ui = await import("@bittery/ui");
mock.module("@bittery/ui", () => ({
	...ui,
	toast: Object.assign((text: string) => said(text), { error: errors }),
}));
const { ItemsProvider, useItems } = await import("./items-provider");
const { ItemActionsProvider, useItemActions } = await import("./item-actions");
const { LeavingProvider } = await import("../frame/leaving");
const { VaultKeyTalkProvider } = await import("../vaults/vault-key-talk");

/** Stands for the card of the Item. Like the card, it is gone once the Item has left its Vault. */
function CardInSource() {
	const { items, vaultById } = useItems();
	const { move } = useItemActions();
	const item = items.find(({ vaultId }) => vaultId === "source");
	const target = vaultById.get("target");
	return item && target ? (
		<button type="button" onClick={() => move(item, target)}>
			Move it
		</button>
	) : null;
}

for (const departure of [
	"projection",
	"lock",
	"account",
	// Both stay open, and somebody only looks at the other one for a moment.
	"selection",
	"unmount",
] as const)
	test(`Move presentation handles ${departure} before the acceptance response`, async () => {
		navigate.mockClear();
		said.mockClear();
		errors.mockClear();
		const transport = createFakeRuntimeTransport();
		const runtime = createRuntimeClient({ transport });
		const release = runtime.session().subscribe(() => {});
		const releaseItems = runtime.items("account").subscribe(() => {});
		await transport.settled();
		const publishSession = (
			access: "unlocked" | "locked" = "unlocked",
			accountId = "account",
			...others: string[]
		) => {
			transport.publish({
				type: "runtimeStatus",
				value: {
					accountId: null,
					closed: false,
					revision: "1",
					accounts: [accountId, ...others].map((accountId) => ({
						accountId,
						access,
						replicaRevision: "1",
						displayIdentity: {
							email: "a@example.test",
							name: "Test Account",
							teamName: null,
							teamAvatarUrl: null,
							serverUrl: "https://vault.example.test",
							secretKeyHint: "A3-A••••",
						},
					})),
				},
			});
			runtime.selectAccount(accountId);
		};
		if (departure === "selection")
			publishSession("unlocked", "account", "other");
		else publishSession();
		const projection = (vaultId: string): ItemsProjection => ({
			accountId: "account",
			replicaRevision: "1",
			nextVaultColor: "blue",
			lastUsed: { items: {}, vaults: {} },
			vaults: ["source", "target"].map((vaultId) => ({
				vaultId,
				name: vaultId,
				vaultType: "personal",
				role: "owner",
				keyRotationDue: false,
				members: [],
				color: "teal",
			})),
			items: [
				{
					accountId: "account",
					itemId: "item",
					vaultId,
					data: { category: "login", data: { title: "Moving" } },
					favorite: false,
					changedBy: { type: "you" },
					status: "authoritative",
					createdAt: "2026-01-01",
					updatedAt: "2026-01-01",
				},
			],
		});
		transport.publish({ type: "items", value: projection("source") });
		const { unmount } = render(
			<RuntimeProvider client={runtime}>
				<ItemsProvider>
					<LeavingProvider>
						<VaultKeyTalkProvider>
							<ItemActionsProvider>
								<CardInSource />
							</ItemActionsProvider>
						</VaultKeyTalkProvider>
					</LeavingProvider>
				</ItemsProvider>
			</RuntimeProvider>,
			{ wrapper: I18nProvider },
		);
		try {
			await act(async () => {
				await transport.settled();
				// Nobody was writing when Bittery locked.
				transport.answer({
					type: "succeeded",
					value: { type: "draftRead", draft: null },
				});
				await transport.settled();
			});
			fireEvent.click(await screen.findByText("Move it"));
			await transport.settled();
			expect(
				transport.calls.flatMap((call) =>
					call.type === "request" ? [JSON.parse(call.requestJson).type] : [],
				),
			).toEqual(["readDraft", "moveItem"]);
			await act(async () => {
				transport.publish({ type: "items", value: projection("target") });
			});
			expect(screen.queryByText("Move it")).toBeNull();
			await act(async () => {
				if (departure === "lock") {
					publishSession("locked");
					publishSession();
				}
				if (departure === "account") {
					publishSession("unlocked", "other");
					publishSession();
				}
				if (departure === "selection") {
					runtime.selectAccount("other");
					runtime.selectAccount("account");
				}
				if (departure === "unmount") unmount();
				transport.answer({
					type: "succeeded",
					value: {
						type: "accepted",
						operationId: "operation",
						itemId: "item",
						replicaRevision: "2",
					},
				});
				await transport.settled();
			});
			expect(said.mock.calls).toEqual(
				departure === "projection" ? [["Moving is now in target"]] : [],
			);
			expect(navigate.mock.calls.length).toBe(
				departure === "projection" ? 1 : 0,
			);
			expect(errors.mock.calls).toEqual([]);
			if (departure === "projection")
				expect(navigate.mock.calls[0]).toEqual([
					{
						to: "/vaults/$vaultId",
						params: { vaultId: "target" },
						search: { itemId: "item" },
						ignoreBlocker: true,
					},
				]);
		} finally {
			cleanup();
			release();
			releaseItems();
			await runtime.close();
		}
	});
