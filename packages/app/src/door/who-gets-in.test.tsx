import { afterEach, expect, mock, test } from "bun:test";
import type { ApiClient } from "@bittery/api-contract";
import { I18nProvider } from "@bittery/i18n/react/browser";
import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { cleanup, render, screen } from "@testing-library/react";
import { PlatformProvider } from "../platform";

const { toast } = await import("@bittery/ui");
mock.module("../frame/messages", () => ({ useToast: () => toast }));
mock.module("@bittery/client-runtime/react", () => ({
	useRuntimeServerAddress: () => ({
		status: "ready",
		data: {
			address: "https://bittery.example/open#k7qm-x2pd-9rtw-h4vz-c3nb",
			shareLinksOpen: true,
		},
	}),
	useRuntimeSetShareLinksOpen: () => ({ isPending: false, mutate: () => {} }),
}));
const { WhoGetsIn } = await import("./who-gets-in");

afterEach(cleanup);

test("an administrator hears when the Server is set up with another address", () => {
	const show = (serverUrl: string) => {
		render(
			<I18nProvider>
				<QueryClientProvider client={new QueryClient()}>
					<PlatformProvider
						platform={{
							serverUrl,
							publicApi: () => ({}) as ApiClient,
							knock: async () => "closed",
							openFile: async () => {},
							onLogOut: () => {},
						}}
					>
						<WhoGetsIn />
					</PlatformProvider>
				</QueryClientProvider>
			</I18nProvider>,
		);
		const note = screen.queryByTestId("other-address")?.textContent;
		cleanup();
		return note;
	};
	expect(show("https://bittery.example")).toBeUndefined();
	expect(show("https://nas.example")).toContain("https://nas.example");
});
