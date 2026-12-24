import "../../testing/jsdom-preload";
import { expect, test } from "bun:test";
import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { act, renderHook, waitFor } from "@testing-library/react";
import type { PropsWithChildren } from "react";
import { createRuntimeClient } from "../../client";
import { createFakeRuntimeTransport } from "../../testing";
import { RuntimeProvider } from "../context";
import {
	useRuntimeOwnShareLinks,
	useRuntimeRevokeShareLink,
} from "./use-runtime-own-share-links";

const link = (id: string, vaultId: string, title: string) => ({
	itemId: `item-${id}`,
	item: { title, vaultId, vaultName: "Customers" },
	link: {
		id,
		status: "active" as const,
		accessMode: "anyone" as const,
		isOneTimeUse: false,
		accessCount: 0,
		maxAccessCount: null,
		allowedEmail: null,
		expiresAt: "2099-01-01T00:00:00Z",
		createdAt: "2026-01-01T00:00:00Z",
		lastAccessedAt: null,
	},
});
const vault = (vaultId: string) => ({
	vaultId,
	name: "Customers",
	color: "teal" as const,
	vaultType: "team" as const,
	role: "owner" as const,
	keyRotationDue: false,
	members: [],
});

test("the list follows a revoked link and forgets a Vault that is hidden", async () => {
	const transport = createFakeRuntimeTransport();
	const client = createRuntimeClient({ transport });
	const queries = new QueryClient();
	const wrapper = ({ children }: PropsWithChildren) => (
		<QueryClientProvider client={queries}>
			<RuntimeProvider client={client}>{children}</RuntimeProvider>
		</QueryClientProvider>
	);
	const { result, unmount } = renderHook(
		() => ({
			links: useRuntimeOwnShareLinks(),
			revoke: useRuntimeRevokeShareLink(),
		}),
		{ wrapper },
	);
	const show = (...vaultIds: string[]) =>
		act(async () =>
			transport.publish({
				type: "items",
				value: {
					accountId: "account-1",
					replicaRevision: "1",
					nextVaultColor: "blue",
					lastUsed: { items: {}, vaults: {} },
					items: [],
					vaults: vaultIds.map(vault),
				},
			}),
		);
	const answer = (links: ReturnType<typeof link>[]) =>
		act(async () => {
			transport.answer({
				type: "succeeded",
				value: { type: "ownShareLinks", links },
			});
		});
	const titles = () =>
		result.current.links.status === "ready"
			? result.current.links.data.map(({ item }) => item?.title)
			: result.current.links.status;

	await act(async () => {
		await transport.settled();
		transport.publish({
			type: "runtimeStatus",
			value: {
				accountId: null,
				revision: "1",
				closed: false,
				accounts: [
					{
						accountId: "account-1",
						replicaRevision: "1",
						access: "unlocked",
						lostChanges: 0,
						unsavedChanges: 0,
					},
				],
			},
		});
		await transport.settled();
	});
	await show("vault-1", "vault-2");
	await answer([link("a", "vault-1", "Bank"), link("b", "vault-2", "Secret")]);
	await waitFor(() => expect(titles()).toEqual(["Bank", "Secret"]));

	void result.current.revoke.mutateAsync({ itemId: "item-a", linkId: "a" });
	await waitFor(() =>
		expect(transport.pendingRequests().at(-1)?.request).toEqual({
			type: "revokeShareLink",
			accountId: "account-1",
			itemId: "item-a",
			linkId: "a",
		}),
	);
	await act(async () => {
		transport.answer({
			type: "succeeded",
			value: { type: "shareLinkRevoked", accountId: "account-1", linkId: "a" },
		});
	});
	await answer([link("b", "vault-2", "Secret")]);
	await waitFor(() => expect(titles()).toEqual(["Secret"]));

	await show("vault-1");
	expect(titles()).toBe("loading");
	await waitFor(() =>
		expect(
			JSON.stringify(
				queries
					.getQueryCache()
					.getAll()
					.map((query) => query.state.data ?? null),
			),
		).not.toContain("Secret"),
	);
	unmount();
	await client.close();
});
