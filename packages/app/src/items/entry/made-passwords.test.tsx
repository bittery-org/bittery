import { afterEach, expect, test } from "bun:test";
import { createRuntimeClient } from "@bittery/client-runtime/client";
import { RuntimeProvider } from "@bittery/client-runtime/react";
import { createFakeRuntimeTransport } from "@bittery/client-runtime/testing";
import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { act, cleanup, renderHook } from "@testing-library/react";
import type { ReactNode } from "react";
import type { Item } from "../items-provider";
import { useMadePasswords } from "./made-passwords";

afterEach(cleanup);

test("a password that somebody has just taken along waits before Core has answered", async () => {
	const transport = createFakeRuntimeTransport();
	const runtime = createRuntimeClient({ transport });
	runtime.session().subscribe(() => {});
	await transport.settled();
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
					replicaRevision: "1",
					displayIdentity: {
						email: "a@example.test",
						name: "Test Account",
						teamName: null,
						teamAvatarUrl: null,
						serverUrl: "https://vault.example.test",
						secretKeyHint: "A3-A••••",
					},
				},
			],
		},
	});
	runtime.selectAccount("account");
	const queries = new QueryClient();
	const { result } = renderHook(useMadePasswords, {
		wrapper: ({ children }: { children: ReactNode }) => (
			<QueryClientProvider client={queries}>
				<RuntimeProvider client={runtime}>{children}</RuntimeProvider>
			</QueryClientProvider>
		),
	});
	await act(() => transport.settled());
	const bank = { id: "bank", accountId: "account" } as Item;
	expect(result.current.waitingFor(bank)).toBeUndefined();

	await act(async () => {
		void result.current.takeAlong(bank, "new password");
		// The query tells its hooks a moment later.
		await Bun.sleep(10);
		await transport.settled();
	});

	const sent = transport.pendingRequests().map(({ request }) => request);
	expect(sent).toContainEqual({
		type: "noteMadePassword",
		accountId: "account",
		password: "new password",
		address: null,
		waitsFor: "bank",
	});
	expect(result.current.waitingFor(bank)).toBe("new password");
});
