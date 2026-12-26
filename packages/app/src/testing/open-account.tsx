/** An open Account with a few Items, for tests of what stands on the page. It replaces the router. */

import { mock } from "bun:test";
import { createRuntimeClient } from "@bittery/client-runtime/client";
import { RuntimeProvider } from "@bittery/client-runtime/react";
import { createFakeRuntimeTransport } from "@bittery/client-runtime/testing";
import { I18nProvider } from "@bittery/i18n/react/browser";
import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { act, render } from "@testing-library/react";
import type { ReactNode } from "react";

/** For the packages that have no testing library of their own. */
export { cleanup, fireEvent, render, screen } from "@testing-library/react";

// The DOM of the tests has these only at its window.
Object.assign(globalThis, {
	innerHeight: 800,
	scrollY: 0,
	scrollTo: () => {},
	scrollBy: () => {},
	getSelection: () => null,
	matchMedia: () => ({
		matches: true,
		addEventListener() {},
		removeEventListener() {},
	}),
	addEventListener: window.addEventListener.bind(window),
	removeEventListener: window.removeEventListener.bind(window),
	KeyboardEvent: (window as unknown as { KeyboardEvent: unknown })
		.KeyboardEvent,
	CSS: { escape: (text: string) => text },
	HTMLInputElement: (window as unknown as { HTMLInputElement: unknown })
		.HTMLInputElement,
	HTMLTextAreaElement: (window as unknown as { HTMLTextAreaElement: unknown })
		.HTMLTextAreaElement,
});
window.matchMedia = globalThis.matchMedia;
window.Element.prototype.scrollIntoView = () => {};
document.createRange().constructor.prototype.getBoundingClientRect = () =>
	document.body.getBoundingClientRect();

/** Where the page is, and what asks before somebody leaves it. */
export const page = {
	search: {} as Record<string, string>,
	params: {} as Record<string, string>,
	pathname: "/vaults",
	leaves: null as ((go: object) => boolean | Promise<boolean>) | null,
};
export const navigate = mock((_to: object) => {});
const router = {
	history: {
		block: ({ blockerFn }: { blockerFn: typeof page.leaves }) => {
			page.leaves = blockerFn;
			return () => {};
		},
		location: { search: "", state: {} },
		back: () => {},
	},
	state: { location: { href: "/vaults" } },
};
type Select = { select?: (value: object) => unknown };
const chosen = (value: object, { select }: Select = {}) =>
	select ? select(value) : value;
const Link = ({ children }: { children?: ReactNode }) => (
	<a href="/">{children}</a>
);
const real = await import("@tanstack/react-router");
mock.module("@tanstack/react-router", () => ({
	...real,
	useNavigate: () => navigate,
	useParams: (options?: Select) => chosen(page.params, options),
	useSearch: (options?: Select) => chosen(page.search, options),
	useLocation: (options?: Select) =>
		chosen({ pathname: page.pathname, state: {} }, options),
	useRouter: () => router,
	Link,
}));

export const vault = (vaultId: string, more: object = {}) => ({
	vaultId,
	name: vaultId,
	vaultType: "personal" as const,
	role: "owner" as const,
	members: [],
	color: "teal" as const,
	keyRotationDue: false,
	...more,
});
export const login = (itemId: string, vaultId: string, data: object = {}) => ({
	itemId,
	vaultId,
	data: { category: "login" as const, data: { title: itemId, ...data } },
	favorite: false,
	changedBy: { type: "you" as const },
	status: "authoritative" as const,
	editGuard: { contentId: "as it was", itemId, vaultId },
	createdAt: "2026-01-01",
	updatedAt: "2026-01-01",
});

/** What a page has read a moment ago is not read again. */
const AS_IN_THE_APP = { defaultOptions: { queries: { staleTime: 60_000 } } };

/** Opens Accounts on this Device. The first one is on the page. */
export async function openAccounts(...accountIds: string[]) {
	const transport = createFakeRuntimeTransport();
	const runtime = createRuntimeClient({ transport });
	const [first = ""] = accountIds;
	let revision = 0;
	const answersIn = async (work: () => void) =>
		act(async () => {
			work();
			await transport.settled();
		});
	type Access = "unlocked" | "locked" | "signedOut";
	const access = (
		states: Record<string, Access>,
		offline: { completeAt: string | null } | null = null,
	) => {
		revision += 1;
		transport.publish({
			type: "runtimeStatus",
			value: {
				accountId: null,
				closed: false,
				revision: String(revision),
				accounts: Object.entries(states).map(([accountId, access]) => ({
					accountId,
					access,
					replicaRevision: "1",
					offline,
					displayIdentity: {
						email: "ada@example.test",
						name: "Ada Example",
						teamName: null,
						teamAvatarUrl: null,
						serverUrl: `https://${accountId}.example.test`,
						secretKeyHint: "A3-A••••",
					},
				})),
			},
		});
	};
	const open = Object.fromEntries(
		accountIds.map((id) => [id, "unlocked" as const]),
	);
	runtime.session().subscribe(() => {});
	for (const accountId of accountIds)
		runtime.items(accountId).subscribe(() => {});
	await transport.settled();
	access(open);
	runtime.selectAccount(first);
	return {
		transport,
		runtime,
		lock: (accountId = first) =>
			answersIn(() => access({ ...open, [accountId]: "locked" })),
		/** From elsewhere, for example with a finger in the browser extension. */
		unlock: () => answersIn(() => access(open)),
		/** The Server does not answer. The copy here was complete then, or never. */
		goOffline: (completeAt: string | null) =>
			answersIn(() => access(open, { completeAt })),
		/** Somebody has ended these from elsewhere. */
		end: (...ended: string[]) =>
			answersIn(() =>
				access({
					...open,
					...Object.fromEntries(ended.map((id) => [id, "signedOut" as const])),
				}),
			),
		select: (accountId: string) =>
			answersIn(() => runtime.selectAccount(accountId)),
		/** What Core shows of an Account from now on. */
		show: (
			vaults: ReturnType<typeof vault>[],
			items: ReturnType<typeof login>[],
			accountId = first,
			/** When somebody used an Item last. */
			lastUsed: Record<string, string> = {},
		) =>
			answersIn(() => {
				revision += 1;
				transport.publish({
					type: "items",
					value: {
						accountId,
						replicaRevision: String(revision),
						nextVaultColor: "blue",
						lastUsed: { items: lastUsed, vaults: {} },
						vaults,
						items: items.map((item) => ({ ...item, accountId })),
					},
				});
			}),
		answer: (outcome: Parameters<typeof transport.answer>[0]) =>
			answersIn(() => transport.answer(outcome)),
		/** Nobody was writing when Bittery locked. */
		answerNoDraft: () =>
			answersIn(() =>
				transport.answer({
					type: "succeeded",
					value: { type: "draftRead", draft: null },
				}),
			),
		/** The requests of this kind that Core has got. */
		sent: (type: string) =>
			transport.calls
				.flatMap((call) =>
					call.type === "request" ? [JSON.parse(call.requestJson)] : [],
				)
				.filter((request) => request.type === type),
		settled: () => answersIn(() => {}),
		render: (children: ReactNode) =>
			render(
				<QueryClientProvider client={new QueryClient(AS_IN_THE_APP)}>
					<RuntimeProvider client={runtime}>{children}</RuntimeProvider>
				</QueryClientProvider>,
				{ wrapper: I18nProvider },
			),
	};
}
