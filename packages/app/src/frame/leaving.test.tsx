import { afterEach, expect, mock, test } from "bun:test";
import { I18nProvider } from "@bittery/i18n/react/browser";
import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import {
	createMemoryHistory,
	createRootRoute,
	createRoute,
	createRouter,
	RouterProvider,
} from "@tanstack/react-router";
import {
	act,
	cleanup,
	fireEvent,
	render,
	screen,
} from "@testing-library/react";
import { type ReactNode, useState } from "react";

// The router moves the page, and the DOM of the tests cannot.
globalThis.scrollTo = () => {};
const person = (accountId: string) => ({
	accountId,
	access: "unlocked",
	displayIdentity: { email: `${accountId}@brandt.example`, name: accountId },
});
const session = {
	accountId: "lena",
	accounts: [person("lena"), person("work")],
};
let select = (_accountId: string) => {};
const react = await import("@bittery/client-runtime/react");
mock.module("@bittery/client-runtime/react", () => ({
	...react,
	useRuntimeSession: () => session,
	useRuntimeClient: () => ({
		selectAccount: (accountId: string) => select(accountId),
	}),
	useRuntimeAccountIdentity: () => person(session.accountId).displayIdentity,
	useRuntimeCurrentUser: () => ({ status: "loading" }),
}));
const { AccountMenu } = await import("./account-menu");
const { LeavingProvider, useLeaveCard, useLoss } = await import("./leaving");
const { useOpenCard } = await import("./open-card");
const { PlatformProvider } = await import("../platform");

afterEach(() => {
	cleanup();
	session.accountId = "lena";
});

/** What somebody has written and would lose. */
function Form({ children }: { children?: ReactNode }) {
	useLoss({ title: "Leave?", text: "", leave: "Discard", stay: "Stay" });
	return children;
}

/** The app at this address, with the router that it really has. */
async function open(address: string, Page: () => ReactNode) {
	const root = createRootRoute({ component: Page });
	const page = (path: string) =>
		createRoute({ getParentRoute: () => root, path });
	const router = createRouter({
		routeTree: root.addChildren([
			page("/vaults"),
			page("/vaults/$vaultId"),
			page("/team"),
		]),
		history: createMemoryHistory({ initialEntries: [address] }),
	});
	await router.load();
	render(
		<QueryClientProvider client={new QueryClient()}>
			<RouterProvider router={router} />
		</QueryClientProvider>,
		{ wrapper: I18nProvider },
	);
	const press = (element: HTMLElement) =>
		act(async () => {
			fireEvent.click(element);
			await new Promise((resolve) => setTimeout(resolve, 20));
		});
	await screen.findByTestId("page");
	return { press, address: () => router.history.location.href };
}

test("whoever goes to another Account is asked once, and leaves the address of the last one", async () => {
	function Page() {
		const [accountId, setAccountId] = useState(session.accountId);
		select = (next) => {
			session.accountId = next;
			setAccountId(next);
		};
		return (
			// As in the app: another Account starts with nothing of the one before.
			<LeavingProvider key={accountId}>
				<PlatformProvider platform={{ onAddAccount() {} } as never}>
					<p data-testid="page">{accountId}</p>
					{accountId === "lena" && <Form />}
					<AccountMenu />
				</PlatformProvider>
			</LeavingProvider>
		);
	}
	const { press, address } = await open("/vaults/home?itemId=bank", Page);
	await press(screen.getByTestId("user-menu"));
	await press(screen.getByTestId("other-account"));
	expect(screen.getByTestId("page").textContent).toBe("lena");
	await press(screen.getByText("Discard"));
	expect(screen.getByTestId("page").textContent).toBe("work");
	expect(screen.queryByText("Discard")).toBeNull();
	expect(address()).toBe("/vaults");
});

test("whoever goes from one card to the next is asked once", async () => {
	function Card() {
		const { openId, open } = useOpenCard("person");
		const leaveCard = useLeaveCard();
		return (
			<>
				<p data-testid="page">{openId}</p>
				<button type="button" onClick={() => leaveCard(() => open("grace"))}>
					Grace
				</button>
			</>
		);
	}
	const { press, address } = await open("/team?person=ada", () => (
		<LeavingProvider>
			<Form>
				<Card />
			</Form>
		</LeavingProvider>
	));
	await press(screen.getByText("Grace"));
	expect(screen.getByTestId("page").textContent).toBe("ada");
	await press(screen.getByText("Discard"));
	expect(screen.getByTestId("page").textContent).toBe("grace");
	expect(address()).toBe("/team?person=grace");
});
