import { afterEach, expect, mock, test } from "bun:test";
import { I18nProvider } from "@bittery/i18n/react/browser";
import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { act, cleanup, render, screen } from "@testing-library/react";
import { type Platform, PlatformProvider } from "../platform";
import { OldAppLine } from "./old-app-notice";

afterEach(cleanup);

async function show(serverRelease: string, more: Partial<Platform>) {
	const get = mock(async () => ({ serverRelease }));
	const platform = {
		serverUrl: "https://bittery.example",
		version: "0.5.2",
		publicApi: () => ({ meta: { get } }),
		...more,
	} as unknown as Platform;
	render(
		<QueryClientProvider client={new QueryClient()}>
			<PlatformProvider platform={platform}>
				<OldAppLine />
			</PlatformProvider>
		</QueryClientProvider>,
		{ wrapper: I18nProvider },
	);
	await act(() => new Promise((done) => setTimeout(done, 20)));
	return { asked: get.mock.calls.length, link: screen.queryByRole("link") };
}
const releasesUrl = "https://releases.example";

test("an app that is older than its Server says so and leads to the new one", async () => {
	const { link } = await show("0.6.0", { releasesUrl });
	expect(link?.getAttribute("href")).toBe(releasesUrl);
	screen.getByText(/newer than this app/);
});

test("an app that is as new says nothing, and one that stays new by itself does not ask", async () => {
	expect((await show("0.5.2", { releasesUrl })).link === null).toBe(true);
	cleanup();
	const web = await show("0.6.0", {});
	expect(web.link === null).toBe(true);
	expect(web.asked).toBe(0);
});
