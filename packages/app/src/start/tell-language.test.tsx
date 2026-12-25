import { afterEach, expect, mock, test } from "bun:test";
import { useI18n } from "@bittery/i18n/react";
import { I18nProvider } from "@bittery/i18n/react/browser";
import {
	cleanup,
	fireEvent,
	render,
	screen,
	waitFor,
} from "@testing-library/react";

const client = { setLanguage: mock(async (_language: string) => {}) };
mock.module("@bittery/client-runtime/react", () => ({
	useRuntimeClient: () => client,
}));
const { TellLanguage } = await import("./tell-language");

afterEach(cleanup);

function ChooseGerman() {
	const { setLocale } = useI18n();
	return (
		<button type="button" onClick={() => setLocale("de", { isStored: false })}>
			Deutsch
		</button>
	);
}

test("Core hears which language the page speaks, also when somebody changes it", async () => {
	render(
		<I18nProvider>
			<TellLanguage />
			<ChooseGerman />
		</I18nProvider>,
	);
	expect(client.setLanguage.mock.lastCall).toEqual(["en"]);
	fireEvent.click(screen.getByRole("button"));
	await waitFor(() => expect(client.setLanguage.mock.lastCall).toEqual(["de"]));
});
