import { afterEach, expect, mock, test } from "bun:test";
import { I18nProvider } from "@bittery/i18n/react/browser";
import { act, cleanup, render } from "@testing-library/react";

const start = mock(async () => "ready");
const warning = mock(
	(_text: string, _options: { action: { onClick: () => void } }) => {},
);
mock.module("./native", () => ({
	resumeLocalServer: start,
}));
mock.module("@bittery/ui", () => ({ toast: { warning } }));
const { LocalServerNotice } = await import("./local-server-notice");

afterEach(() => {
	cleanup();
	warning.mockClear();
	start.mockClear();
});

async function open() {
	await act(async () => {
		render(<LocalServerNotice />, { wrapper: I18nProvider });
	});
}

test("a remote or healthy local setup stays quiet", async () => {
	await open();
	expect(warning).not.toHaveBeenCalled();
	expect(start).toHaveBeenCalledTimes(1);
});

test("an unavailable local Server can be retried without leaving the saved copy", async () => {
	start.mockRejectedValueOnce(new Error("offline"));
	start.mockRejectedValueOnce(new Error("private diagnostic"));
	await open();
	expect(start).toHaveBeenCalledTimes(1);
	const retry = async () => {
		await act(async () => warning.mock.calls.at(-1)?.[1].action.onClick());
	};
	expect(warning.mock.calls[0]?.[0]).toContain("offline");
	await retry();
	expect(warning).toHaveBeenCalledTimes(2);
	await retry();
	expect(start).toHaveBeenCalledTimes(3);
	expect(warning).toHaveBeenCalledTimes(2);
});
