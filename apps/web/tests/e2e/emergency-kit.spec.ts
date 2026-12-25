import { mkdtempSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import path from "node:path";
import type { Page } from "@playwright/test";
import { encodeQR } from "qr";
import {
	createInvitation,
	expect,
	generateTestUser,
	openInvitedSignup,
	readSheet,
	saveSheet,
	showKit,
	type TestUser,
	test,
	waitForAppReady,
} from "../fixtures/auth";
import { mailOutboxNow, waitForCode } from "../fixtures/mail-outbox";
import { uiText } from "../fixtures/messages";
import {
	openAllItems,
	openSettings,
	VAULT_READY_TIMEOUT_MS,
} from "../fixtures/vault";

/**
 * The Emergency Kit comes back: from its file, and from the paper with a camera. The camera of these
 * tests is a film of the sheet, because a browser under test has none.
 */

const film = path.join(
	mkdtempSync(path.join(tmpdir(), "bittery-kit-")),
	"sheet.y4m",
);
test.use({
	launchOptions: {
		args: [
			"--use-fake-ui-for-media-stream",
			"--use-fake-device-for-media-stream",
			`--use-file-for-fake-video-capture=${film}`,
		],
	},
});

const TEST_BUDGET_MS = 240_000;

/** What Core writes on every sheet, see `emergency_kit.rs`. */
const textOf = (server: string, user: TestUser) =>
	`bittery:emergency-kit?${new URLSearchParams({
		v: "1",
		server,
		email: user.email,
		secretKey: user.secretKey,
		recoveryKey: user.recoveryKey ?? "",
	})}`;

/** A film of a white sheet with this code. */
function filmCode(text: string) {
	const [width, height, cell] = [640, 480, 6];
	const cells = encodeQR(text, "raw", { ecc: "medium", border: 2 });
	const left = Math.floor((width - cells.length * cell) / 2);
	const top = Math.floor((height - cells.length * cell) / 2);
	const light = Buffer.alloc(width * height, 235);
	cells.forEach((row, y) => {
		row.forEach((isDark, x) => {
			if (!isDark) return;
			for (let line = 0; line < cell; line += 1) {
				const at = (top + y * cell + line) * width + left + x * cell;
				light.fill(16, at, at + cell);
			}
		});
	});
	const frame = Buffer.concat([
		Buffer.from("FRAME\n"),
		light,
		Buffer.alloc((width * height) / 2, 128),
	]);
	writeFileSync(
		film,
		Buffer.concat([
			Buffer.from(`YUV4MPEG2 W${width} H${height} F10:1 Ip A1:1 C420jpeg\n`),
			frame,
			frame,
		]),
	);
}

let user: TestUser;
let sheet: Buffer;
/** As Core names it, on the sheet too. */
let server: string;

test.beforeAll(async ({ browser }) => {
	test.setTimeout(TEST_BUDGET_MS);
	filmCode("https://somewhere.example.test");
	const context = await browser.newContext();
	try {
		const page = await context.newPage();
		user = generateTestUser();
		await openInvitedSignup(
			page,
			createInvitation(user.email, user.organizationName),
		);
		await page.locator("#name").fill(user.name);
		await page.locator("#password").fill(user.password);
		await page.keyboard.press("Enter");
		// The code is on the sheet that is shown, too.
		await expect(page.getByTestId("kit-code")).toBeVisible();
		sheet = await saveSheet(page);
		user = { ...user, ...readSheet(sheet) };

		// Something else is not the kit, and "Later" would be a way on.
		await page.locator("#last-characters").fill("22222");
		await page.getByTestId("kit-done").click();
		await expect(page.getByRole("alert")).toHaveText(uiText("kit_check_wrong"));
		await showKit(page, user.secretKey);
		await page.waitForURL("**/team", { timeout: VAULT_READY_TIMEOUT_MS });
		await openSettings(page);
		await expect(page.getByTestId("setting-kit")).toContainText(
			uiText("kit_checked_today"),
		);
		server = await page.evaluate(async () => {
			const url = "/src/lib/runtime.ts";
			const { runtimeClient } = await import(/* @vite-ignore */ url);
			return runtimeClient.session().getSnapshot().accounts[0].displayIdentity
				.serverUrl;
		});
	} finally {
		await context.close();
	}
});

async function enterEmail(page: Page, address: string): Promise<void> {
	await page.goto("/login");
	await page.locator("#email").fill(address, { timeout: 60_000 });
	await page.keyboard.press("Enter");
	await expect(page.locator("#secretKey")).toBeVisible();
}

const chooseFile = (page: Page, name: string, buffer: Buffer) =>
	page
		.getByTestId("kit-file")
		.setInputFiles({ name, buffer, mimeType: "application/pdf" });

test("the file of the kit signs in on a second device", async ({ page }) => {
	test.setTimeout(TEST_BUDGET_MS);
	await enterEmail(page, user.email);
	const key = page.locator("#secretKey");
	await chooseFile(page, "invoice.pdf", Buffer.from("%PDF-1.7\nno kit"));
	await expect(page.getByRole("alert")).toHaveText(uiText("kit_read_no_kit"));
	await expect(key).toHaveValue("");

	await chooseFile(page, "kit.pdf", sheet);
	await expect(key).toHaveValue(user.secretKey);
	await page.keyboard.press("Enter");
	await page.locator("#password").fill(user.password);
	await page.keyboard.press("Enter");
	await waitForAppReady(page);
	await openAllItems(page);
});

test("a kit for another address is not used without a question", async ({
	page,
}) => {
	test.setTimeout(TEST_BUDGET_MS);
	const other = generateTestUser().email;
	await enterEmail(page, other);
	const key = page.locator("#secretKey");
	await chooseFile(page, "kit.pdf", sheet);
	const question = page.getByTestId("other-kit");
	await expect(question).toContainText(user.email);
	await expect(question).toContainText(other);
	await question.getByRole("button", { name: uiText("cancel") }).click();
	await expect(key).toHaveValue("");

	await chooseFile(page, "kit.pdf", sheet);
	await question.getByRole("button", { name: uiText("kit_other_use") }).click();
	await expect(key).toHaveValue(user.secretKey);
});

test("the camera reads the code, and is off as soon as it has the key", async ({
	page,
}) => {
	test.setTimeout(TEST_BUDGET_MS);
	await page.addInitScript(() => {
		const media = navigator.mediaDevices;
		const original = media.getUserMedia.bind(media);
		const tracks: MediaStreamTrack[] = [];
		media.getUserMedia = async (constraints) => {
			const stream = await original(constraints);
			tracks.push(...stream.getTracks());
			return stream;
		};
		Object.assign(globalThis, {
			cameras: () => tracks.map(({ readyState }) => readyState),
		});
	});
	const cameras = () =>
		page.evaluate(() =>
			(globalThis as unknown as { cameras: () => string[] }).cameras(),
		);

	// The code of something else is no kit, and the camera looks on until somebody closes it.
	await enterEmail(page, user.email);
	const scan = page
		.getByRole("button", { name: uiText("kit_scan"), exact: true })
		.first();
	await scan.click();
	const scanner = page.getByTestId("code-scanner");
	await expect(scanner).toContainText(uiText("kit_scan_other"), {
		timeout: VAULT_READY_TIMEOUT_MS,
	});
	expect(await cameras()).toEqual(["live"]);
	await page.keyboard.press("Escape");
	await expect(scanner).toBeHidden();
	expect(await cameras()).toEqual(["ended"]);

	filmCode(textOf(server, user));
	await scan.click();
	await expect(page.locator("#secretKey")).toHaveValue(user.secretKey, {
		timeout: VAULT_READY_TIMEOUT_MS,
	});
	await expect(scanner).toBeHidden();
	expect(await cameras()).toEqual(["ended", "ended"]);
	await expect(
		page.getByRole("button", { name: uiText("outside_continue") }),
	).toBeFocused();
	await page.keyboard.press("Enter");
	await page.locator("#password").fill(user.password);
	await page.keyboard.press("Enter");
	await waitForAppReady(page);
});

test("the same file recovers the Account, with only the Recovery Key from it", async ({
	page,
}) => {
	test.setTimeout(TEST_BUDGET_MS);
	const since = mailOutboxNow();
	await page.goto("/recover");
	await page.locator("#email").fill(user.email, { timeout: 60_000 });
	await page.keyboard.press("Enter");
	const digits = page.getByTestId("code-input").locator("input");
	await expect(digits.first()).toBeFocused({ timeout: VAULT_READY_TIMEOUT_MS });
	const code = await waitForCode({
		purpose: "recovery",
		email: user.email,
		since,
	});
	for (const digit of code) await page.keyboard.press(digit);
	await page.keyboard.press("Enter");

	await expect(page.locator("#recoveryKey")).toBeVisible({
		timeout: VAULT_READY_TIMEOUT_MS,
	});
	await chooseFile(page, "kit.pdf", sheet);
	await expect(page.locator("#recoveryKey")).toHaveValue(
		user.recoveryKey ?? "",
	);
	await page.keyboard.press("Enter");
	await page.locator("#password").fill(`${user.password}-new`);
	await page.keyboard.press("Enter");
	await expect(page.getByTestId("kit-download")).toBeVisible({
		timeout: TEST_BUDGET_MS,
	});
	const recovered = readSheet(await saveSheet(page));
	expect(recovered.recoveryKey).not.toBe(user.recoveryKey);
	expect(recovered.secretKey).not.toBe(user.secretKey);
	await page.getByTestId("kit-later").click();
	await waitForAppReady(page);
});
