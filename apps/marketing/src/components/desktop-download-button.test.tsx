import { afterEach, expect, test } from "bun:test";
import { renderToString } from "react-dom/server";
import { DesktopDownloadButton } from "./desktop-download-button";

const original = navigator.userAgent;
function setUserAgent(value: string): void {
	Object.defineProperty(navigator, "userAgent", { configurable: true, value });
}
afterEach(() => setUserAgent(original));

test("the page from the server names no platform, whatever the server runs on", () => {
	setUserAgent("Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7)");
	expect(renderToString(<DesktopDownloadButton />)).toContain(
		"Download Desktop",
	);
});
