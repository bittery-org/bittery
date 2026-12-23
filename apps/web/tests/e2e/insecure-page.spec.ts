import { expect, test } from "@playwright/test";
import { uiText } from "../fixtures/messages";

/** A name that is not `localhost`, so the browser treats the page like one from another computer. */
const OTHER_COMPUTER = "bittery.test";

test.use({
	launchOptions: {
		args: [`--host-resolver-rules=MAP ${OTHER_COMPUTER} 127.0.0.1`],
	},
});

test("a page over plain HTTP from another computer says that it needs HTTPS", async ({
	page,
	baseURL,
}) => {
	const origin = new URL(baseURL ?? "");
	origin.hostname = OTHER_COMPUTER;
	const token = "0123456789abcdefghijklmnopqrstuv";
	for (const path of ["/login", `/invite/${token}`, `/share/${token}#key`]) {
		await page.goto(new URL(path, origin).href);
		await expect(
			page.getByRole("heading", { name: uiText("insecure_page_title") }),
		).toBeVisible({ timeout: 30000 });
		await expect(page.getByRole("textbox")).toHaveCount(0);
	}
});
