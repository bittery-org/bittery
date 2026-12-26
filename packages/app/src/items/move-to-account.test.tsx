import { expect, mock, test } from "bun:test";
import { createRuntimeClient } from "@bittery/client-runtime/client";
import { RuntimeProvider } from "@bittery/client-runtime/react";
import { createFakeRuntimeTransport } from "@bittery/client-runtime/testing";
import { I18nProvider } from "@bittery/i18n/react/browser";
import { act, fireEvent, render, screen } from "@testing-library/react";
import { useRef } from "react";

const said = mock((_text: string) => {});
const router = {
	history: { block: () => () => {}, location: { search: "", state: {} } },
};
mock.module("@tanstack/react-router", () => ({
	useNavigate: () => () => {},
	useParams: () => ({}),
	useSearch: ({ select }: { select: (search: object) => unknown }) =>
		select({}),
	useRouter: () => router,
}));
const ui = await import("@bittery/ui");
mock.module("@bittery/ui", () => ({
	...ui,
	toast: Object.assign((text: string) => said(text), {
		loading: said,
		error: said,
	}),
}));
const { ItemsProvider, useItems } = await import("./items-provider");
const { ItemActionsProvider } = await import("./item-actions");
const { MoveChooser } = await import("./move-chooser");
const { LeavingProvider } = await import("../frame/leaving");
const { VaultKeyTalkProvider } = await import("../vaults/vault-key-talk");

function OpenChooser() {
	const [item] = useItems().items;
	const at = useRef<HTMLElement>(null);
	return item ? (
		<MoveChooser item={item} isOpen onChange={() => {}} at={at} />
	) : null;
}

const vault = (vaultId: string) => ({
	vaultId,
	name: vaultId,
	vaultType: "personal" as const,
	role: "owner" as const,
	members: [],
	color: "teal" as const,
});

test("the list offers the Vaults of the other open Account, and an ended move names nothing", async () => {
	const transport = createFakeRuntimeTransport();
	const runtime = createRuntimeClient({ transport });
	runtime.session().subscribe(() => {});
	runtime.items("mine").subscribe(() => {});
	await transport.settled();
	transport.publish({
		type: "runtimeStatus",
		value: {
			accountId: null,
			closed: false,
			revision: "1",
			accounts: ["mine", "other"].map((accountId) => ({
				accountId,
				access: "unlocked",
				replicaRevision: "1",
				displayIdentity: {
					email: "a@example.test",
					name: "Test Account",
					teamName: null,
					teamAvatarUrl: null,
					serverUrl: `https://${accountId}.example.test`,
					secretKeyHint: "A3-A••••",
				},
			})),
		},
	});
	runtime.selectAccount("mine");
	transport.publish({
		type: "items",
		value: {
			accountId: "mine",
			replicaRevision: "1",
			nextVaultColor: "blue",
			lastUsed: { items: {}, vaults: {} },
			vaults: [{ ...vault("Home"), keyRotationDue: false }],
			items: [
				{
					accountId: "mine",
					itemId: "item",
					vaultId: "Home",
					data: { category: "login", data: { title: "Moving" } },
					favorite: false,
					changedBy: { type: "you" },
					status: "authoritative",
					createdAt: "2026-01-01",
					updatedAt: "2026-01-01",
				},
			],
		},
	});
	render(
		<RuntimeProvider client={runtime}>
			<ItemsProvider>
				<LeavingProvider>
					<VaultKeyTalkProvider>
						<ItemActionsProvider>
							<OpenChooser />
						</ItemActionsProvider>
					</VaultKeyTalkProvider>
				</LeavingProvider>
			</ItemsProvider>
		</RuntimeProvider>,
		{ wrapper: I18nProvider },
	);
	await act(async () => {
		await transport.settled();
		// Nobody was writing when Bittery locked.
		transport.answer({
			type: "succeeded",
			value: { type: "draftRead", draft: null },
		});
		await transport.settled();
	});
	await act(async () => {
		await transport.settled();
		transport.publish({
			type: "writableVaultCatalog",
			value: {
				revision: "1",
				vaults: [
					{ ...vault("Home"), accountId: "mine" },
					{ ...vault("Office"), accountId: "other" },
				],
			},
		});
	});
	expect(screen.getAllByText("Home")).toHaveLength(1);
	screen.getByText("a@example.test, other.example.test");

	await act(async () => {
		fireEvent.click(screen.getByText("Office"));
		await transport.settled();
	});
	const sent = transport.calls.flatMap((call) =>
		call.type === "request" ? [JSON.parse(call.requestJson)] : [],
	);
	expect(sent).toEqual([
		{ type: "readDraft", accountId: "mine" },
		{
			type: "moveItemToAccount",
			accountId: "mine",
			itemId: "item",
			targetAccountId: "other",
			targetVaultId: "Office",
		},
	]);
	await act(async () => {
		transport.answer({
			type: "failed",
			value: { code: "CANCELLED", message: "locked" },
		});
		await transport.settled();
	});
	const last = said.mock.calls.at(-1)?.[0] ?? "";
	expect(last).toContain("both accounts");
	expect(last).not.toContain("Moving");
	await runtime.close();
});
