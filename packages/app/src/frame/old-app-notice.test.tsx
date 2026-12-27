import { afterEach, expect, mock, test } from "bun:test";
import { I18nProvider } from "@bittery/i18n/react/browser";
import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { cleanup, render, screen } from "@testing-library/react";
import { type Platform, PlatformProvider } from "../platform";
import { OldAppLine } from "./old-app-notice";

afterEach(cleanup);

const serverRelease = "0.6.0";
const releasesUrl = "https://releases.example";

function show(more: Partial<Platform>) {
	const client = new QueryClient();
	const get = mock(async () => ({ serverRelease }));
	const platform = {
		serverUrl: "https://bittery.example",
		publicApi: () => ({ meta: { get } }),
		...more,
	} as unknown as Platform;
	const notice = (version: string) => (
		<QueryClientProvider client={client}>
			<PlatformProvider platform={{ ...platform, version }}>
				<OldAppLine />
			</PlatformProvider>
		</QueryClientProvider>
	);
	const { rerender } = render(notice("0.5.2"), { wrapper: I18nProvider });
	return { get, update: () => rerender(notice(serverRelease)) };
}

test("the download link stays visible until the app is as new as its Server", async () => {
	const { get, update } = show({ releasesUrl });
	const link = await screen.findByRole("link");
	expect(link.getAttribute("href")).toBe(releasesUrl);
	screen.getByText(/newer than this app/);
	expect(get).toHaveBeenCalledTimes(1);

	update();
	expect(screen.queryByRole("link")).toBeNull();
});

test("an app that stays new by itself does not ask", () => {
	const { get } = show({});
	expect(get).not.toHaveBeenCalled();
	expect(screen.queryByRole("link")).toBeNull();
});
