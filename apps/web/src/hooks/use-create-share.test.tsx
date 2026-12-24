import { expect, test } from "bun:test";
import { createRuntimeClient } from "@bittery/client-runtime/client";
import type { RuntimeOutcome } from "@bittery/client-runtime/protocol";
import { RuntimeProvider } from "@bittery/client-runtime/react";
import { createFakeRuntimeTransport } from "@bittery/client-runtime/testing";
import { act } from "react";
import { createRoot } from "react-dom/client";
import { I18nProvider } from "@/providers/i18n-provider";
import { type CreateShareInput, useCreateShare } from "./use-create-share";

const input = {
	item: { id: "item", accountId: "account" },
	accessMode: "anyone",
	expiresIn: "7days",
	isOneTimeUse: false,
} as CreateShareInput;

async function mounted() {
	const transport = createFakeRuntimeTransport();
	const runtime = createRuntimeClient({ transport });
	const release = runtime.session().subscribe(() => {});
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
	let create: ReturnType<typeof useCreateShare>["mutateAsync"] | undefined;
	function Host() {
		create = useCreateShare().mutateAsync;
		return null;
	}
	const root = createRoot(document.createElement("div"));
	await act(async () =>
		root.render(
			<I18nProvider>
				<RuntimeProvider client={runtime}>
					<Host />
				</RuntimeProvider>
			</I18nProvider>,
		),
	);
	if (!create) throw new Error("Host did not mount");
	return {
		transport,
		root,
		create,
		async close() {
			release();
			await runtime.close();
		},
	};
}

test("a created link comes back with the answer", async () => {
	const { transport, create, close } = await mounted();
	const creating = create(input);
	await transport.settled();
	expect(transport.pendingRequests()[0]?.request).toEqual({
		type: "createShare",
		accountId: "account",
		itemId: "item",
		draft: {
			accessMode: "anyone",
			expiresIn: "7days",
			isOneTimeUse: false,
			showSenderName: false,
			includeOneTimeSecret: false,
		},
	});
	transport.answer({
		type: "succeeded",
		value: {
			type: "shareLinkCreated",
			accountId: "account",
			itemId: "item",
			link: {
				shareLinkId: "share-1",
				shareUrl: "https://app.example.test/share/token#key",
				expiresAt: "2099-01-02T03:04:05Z",
			},
		},
	});
	expect(await creating).toEqual({
		accountId: "account",
		itemId: "item",
		shareUrl: "https://app.example.test/share/token#key",
	});
	await close();
});

for (const [name, outcome, text] of [
	[
		"offline",
		{
			type: "failed",
			value: { code: "CONNECTION_REQUIRED", message: "unreachable" },
		},
		/needs a connection to the server/,
	],
	[
		"without any answer",
		{
			type: "failed",
			value: { code: "OUTCOME_UNKNOWN", message: "nobody knows" },
		},
		/a link you did not get, revoke it/,
	],
	[
		"in a Vault that is only for reading",
		{
			type: "succeeded",
			value: { type: "shareLinkRefused", reason: "readOnly" },
		},
		/only view this vault/,
	],
] as [string, RuntimeOutcome, RegExp][])
	test(`${name} the person reads what to do`, async () => {
		const { transport, create, close } = await mounted();
		const answering = create(input);
		await transport.settled();
		transport.answer(outcome);
		expect(await answering).toEqual({ problem: expect.stringMatching(text) });
		await close();
	});

test("a retained callback asks for nothing after unmount", async () => {
	const { transport, root, create, close } = await mounted();
	await act(async () => root.unmount());
	const outcome = await create(input).catch((error: Error) => error.name);
	expect(outcome).toBe("AbortError");
	expect(transport.pendingRequests()).toEqual([]);
	await close();
});
