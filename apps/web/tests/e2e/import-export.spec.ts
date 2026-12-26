import { readFile, writeFile } from "node:fs/promises";
import type { VaultExportPayload } from "@bittery/app";
import type { BrowserContext, Locator, Page } from "@playwright/test";
import JSZip from "jszip";
import { nanoid } from "nanoid";
import {
	expect,
	generateTestUser,
	signUp,
	type TestUser,
	test,
} from "../fixtures/auth";
import {
	buildOnePasswordArchive,
	createFixtureScratchDir,
	localFixture,
	readBttrxPayload,
	sharedFixture,
} from "../fixtures/import-files";
import { uiText } from "../fixtures/messages";
import {
	attachFile,
	createItem,
	createVault,
	editItem,
	itemRow,
	itemRowTitles,
	openAllItems,
	openItem,
	openSetting,
	openSettings,
	settingsPage,
	toastWithText,
	trashItem,
	VAULT_READY_TIMEOUT_MS,
} from "../fixtures/vault";

/**
 * Import and export at `/settings`: an export fixture per provider driven
 * through the import, the warnings and errors it raises, and a
 * `.bttrx` round trip that exports the account and imports the archive back.
 *
 * ONE signup for the whole file, and one browser context that every test shares.
 * Nothing here changes a credential, so no test needs a fresh context - and a
 * context per test would buy nothing but an SRP handshake each, on top of the
 * signup that already dominates the file.
 *
 * The tests are ordered, not independent: the round trip runs first, while the
 * account still holds only the two seeded items, so the archive it exports is
 * small and its contents are known. Every provider import after it adds vaults
 * and items that a later export would have to carry.
 *
 * A Vault of the file whose name is there already goes into that one, unless the
 * person says otherwise. So the CSV of Bitwarden lands beside its JSON.
 */

// Ordering already comes from `fullyParallel: false`; serial mode is here for
// the failure semantics, so one break skips the rest instead of cascading.
test.describe.configure({ mode: "serial" });

/** Signup and the seed items. */
const SETUP_BUDGET_MS = 300000;

/** One import: parse, encryption and upload. */
const IMPORT_BUDGET_MS = 240000;

const suffix = nanoid(6);

const seed = {
	vaultName: `Export Source ${suffix}`,
	loginTitle: `Export Login ${suffix}`,
	noteTitle: `Export Note ${suffix}`,
};

let context: BrowserContext;
let page: Page;
let user: TestUser;
let scratchDir: string;

test.beforeAll(async ({ browser }) => {
	test.setTimeout(SETUP_BUDGET_MS);
	scratchDir = createFixtureScratchDir();
	context = await browser.newContext();
	page = await context.newPage();
	user = await signUp(page, generateTestUser());

	await createVault(page, seed.vaultName);
	await createItem(page, "login", async (sheet) => {
		await sheet.locator("#title").fill(seed.loginTitle);
		await sheet.locator("#username").fill(`exporter_${suffix}`);
		await sheet.locator("#password").fill(`Export-Pass-${suffix}!`);
		await sheet.locator("#url").fill("https://export.example.com");
	});
	await createItem(page, "secure-note", async (sheet) => {
		await sheet.locator("#title").fill(seed.noteTitle);
		await sheet
			.locator("#note")
			.fill(`Seeded for the export round trip ${suffix}`);
	});

	// The export reads what the server holds, so a seed that silently lost an item
	// would surface as a short archive rather than as a broken fixture.
	expect((await itemRowTitles(page)).sort()).toEqual(
		[seed.loginTitle, seed.noteTitle].sort(),
	);
});

test.afterAll(async () => {
	await context?.close();
});

/** Open one part of the data in the settings, wherever the page is. */
async function openData(id: "import" | "export"): Promise<Locator> {
	if (!(await settingsPage(page).isVisible())) await openSettings(page);
	return openSetting(page, id);
}

/** Choose the app that the export comes from. */
async function chooseProvider(card: Locator, providerId: string) {
	await card.getByTestId(`import-provider-${providerId}`).click();
	await expect(card.getByTestId("import-file-input")).toBeAttached();
}

/** Hand the export file to the hidden file input and wait for what was found in it. */
async function uploadExport(card: Locator, filePath: string): Promise<void> {
	await card.getByTestId("import-file-input").setInputFiles(filePath);
	await expect(card.getByTestId("import-found")).toBeVisible({
		timeout: VAULT_READY_TIMEOUT_MS,
	});
}

/** The export is refused with this sentence, and there is nothing to confirm. */
async function uploadRejectedExport(
	card: Locator,
	filePath: string,
	expectedMessage: string,
): Promise<void> {
	await card.getByTestId("import-file-input").setInputFiles(filePath);
	await expect(card.getByTestId("import-error")).toHaveText(expectedMessage, {
		timeout: VAULT_READY_TIMEOUT_MS,
	});
	await expect(card.getByTestId("import-confirm-button")).toBeHidden();
}

/** What was found, and where Bittery means to put it. `null` is a new Vault. */
async function expectFound(
	card: Locator,
	expected: {
		vaults: { name: string; items: number; target?: string }[];
		warnings: string[];
	},
): Promise<void> {
	const rows = card.getByTestId("import-vault");
	await expect(rows).toHaveCount(expected.vaults.length);
	for (const [index, vault] of expected.vaults.entries()) {
		const row = rows.nth(index);
		await expect(row).toContainText(vault.name);
		await expect(row).toContainText(
			vault.items === 1
				? uiText("items_count_one")
				: uiText("items_count", { count: vault.items }),
		);
		await expect(
			row.getByRole("button", {
				name: uiText("import_target", { vault: vault.name }),
			}),
		).toContainText(vault.target ?? uiText("vault_new"));
	}
	if (expected.warnings.length === 0)
		return expect(card.getByText(uiText("import_warnings_one"))).toBeHidden();
	await card.getByRole("button", { name: uiText("ui_show") }).click();
	const warnings = card.getByTestId("import-warnings").getByRole("listitem");
	await expect(warnings).toHaveText(expected.warnings);
}

/** Start the import, wait until everything is there and go to the Items. */
async function confirmImport(
	card: Locator,
	expected: { items: number; vaults: number },
): Promise<void> {
	await card.getByTestId("import-confirm-button").click();
	const done = card.getByTestId("import-done");
	await expect(done).toBeVisible({ timeout: VAULT_READY_TIMEOUT_MS });
	await expect(done.getByRole("status")).toHaveText(
		expected.items === 1
			? uiText("import_done_one")
			: expected.vaults === 1
				? uiText("import_done_vault", { count: expected.items })
				: uiText("import_done", {
						count: expected.items,
						vaults: expected.vaults,
					}),
	);
	await expect(card.getByTestId("import-failures")).toHaveCount(0);
	await done.getByRole("button", { name: uiText("import_to_items") }).click();
	await page.waitForURL((url) => url.pathname === "/vaults");
}

/** Download the export and answer where it lies. Without a choice every Vault is in it. */
async function downloadExport(
	name: string,
	choose?: (card: Locator) => Promise<void>,
): Promise<string> {
	const card = await openData("export");
	await choose?.(card);
	const downloading = page.waitForEvent("download");
	// Nothing leaves Core before the master password is right.
	await card.locator("#export-password").fill("not the password");
	await card.getByTestId("export-confirm-button").click();
	await expect(card).toContainText(uiText("error_master_password_wrong"));
	await card.locator("#export-password").fill(user.password);
	await card.getByTestId("export-confirm-button").click();
	const download = await downloading;
	expect(download.suggestedFilename()).toBe("bittery-export.bttrx");
	await expect(toastWithText(page, uiText("export_done"))).toBeVisible();
	// The provider matches on the file extension, and `download.path()` has none.
	const archivePath = `${scratchDir}/${name}.bttrx`;
	await download.saveAs(archivePath);
	return archivePath;
}

/**
 * Open a Vault the import created and wait for its exact rendered Item titles.
 *
 * Navigate through the app so the process-owned Runtime keeps its live keys.
 * Full document navigation deliberately locks Runtime and belongs to restart acceptance.
 */
async function openImportedVault(vaultName: string) {
	// So many Vaults are more than the column has room for. The list of all finds each by its name.
	await page
		.getByRole("button", { name: uiText("vaults_all"), exact: true })
		.or(
			page
				.getByTestId("vault-nav-link")
				.filter({ has: page.getByText(vaultName, { exact: true }) }),
		)
		.first()
		.click({ timeout: VAULT_READY_TIMEOUT_MS });
	const search = page.getByRole("combobox", { name: uiText("vault_find") });
	const head = page
		.getByTestId("vault-detail-list")
		.getByRole("heading", { name: vaultName, exact: true });
	await expect(search.or(head)).toBeVisible();
	if (await search.isVisible()) {
		await search.fill(vaultName);
		await page
			.getByRole("option", { name: vaultName, exact: true })
			.click({ timeout: VAULT_READY_TIMEOUT_MS });
	}
	await expect(head).toBeVisible({ timeout: VAULT_READY_TIMEOUT_MS });
}

async function expectImportedVaultItems(
	vaultName: string,
	expectedTitles: string[],
): Promise<void> {
	await openImportedVault(vaultName);
	// A URL change can precede rendering, and another Vault can have the same number
	// of rows. Poll the exact titles as well; duplicates remain separate expected rows.
	await expect
		.poll(async () => (await itemRowTitles(page)).sort(), {
			timeout: VAULT_READY_TIMEOUT_MS,
		})
		.toEqual([...expectedTitles].sort());
}

test("a .bttrx export round-trips: the archive carries the account, and importing it brings the items back", async () => {
	test.setTimeout(IMPORT_BUDGET_MS);
	const text = "Content to carry through a Bittery archive";
	await openItem(page, seed.noteTitle);
	await attachFile(page, "export.txt", Buffer.from(text));
	const archivePath = await downloadExport("round-trip");

	const payload = await readBttrxPayload(archivePath);
	expect(payload.version).toBe("1");
	expect(payload.vaults.map((vault) => vault.name)).toEqual([seed.vaultName]);
	expect(payload.metadata).toEqual({ totalItems: 2, totalVaults: 1 });
	expect(payload.items.map((item) => item.data.title).sort()).toEqual(
		[seed.loginTitle, seed.noteTitle].sort(),
	);

	const card = await openData("import");
	await chooseProvider(card, "bittery-bttrx");
	await uploadExport(card, archivePath);
	// A Vault with this name is there already, and here it is meant to stay as it is.
	await expectFound(card, {
		vaults: [{ name: seed.vaultName, items: 2, target: seed.vaultName }],
		warnings: [],
	});
	const sameTitles = uiText("import_same_title", { count: 2 });
	await expect(card).toContainText(sameTitles);
	await card
		.getByRole("button", {
			name: uiText("import_target", { vault: seed.vaultName }),
		})
		.click();
	await page.getByRole("option", { name: uiText("vault_new") }).click();
	await expect(card).not.toContainText(sameTitles);
	await confirmImport(card, { items: 2, vaults: 1 });

	const links = page
		.getByTestId("vault-nav-link")
		.filter({ hasText: seed.vaultName });
	await expect(links).toHaveCount(2);
	for (const link of await links.all()) {
		await link.click();
		await expect
			.poll(async () => (await itemRowTitles(page)).sort(), {
				timeout: VAULT_READY_TIMEOUT_MS,
			})
			.toEqual([seed.loginTitle, seed.noteTitle].sort());
		await openItem(page, seed.noteTitle);
		const downloading = page.waitForEvent("download");
		await page
			.getByRole("button", {
				name: uiText("item_file_download", { name: "export.txt" }),
			})
			.click();
		expect(await readFile(await (await downloading).path(), "utf8")).toBe(text);
	}
	const restored = await readBttrxPayload(await downloadExport("restored"));
	const notes = restored.items.filter(
		(item) => item.data.title === seed.noteTitle,
	);
	expect(notes).toHaveLength(2);
	for (const note of notes)
		expect(note).toMatchObject({
			attachments: [{ filename: "export.txt", contentType: "text/plain" }],
		});
});

test("a 1Password .1pux import maps two vaults, skips the archived item and warns about it", async () => {
	test.setTimeout(IMPORT_BUDGET_MS);
	const archivePath = await buildOnePasswordArchive(scratchDir);

	const card = await openData("import");
	await chooseProvider(card, "1password-1pux");
	await uploadExport(card, archivePath);
	await expectFound(card, {
		vaults: [
			{ name: "1P Private", items: 2 },
			{ name: "1P Shared", items: 1 },
		],
		warnings: [
			uiText("vaults_import_warning_archived_skipped", {
				title: "1PUX Retired Login",
			}),
		],
	});
	await confirmImport(card, { items: 3, vaults: 2 });

	await expectImportedVaultItems(
		"1P Private",
		["1PUX GitHub", "1PUX Recovery Codes"].sort(),
	);
	await expectImportedVaultItems("1P Shared", ["1PUX Visa"]);
});

test("a Bitwarden .json import drops the empty folder, warns twice and imports every supported category", async () => {
	test.setTimeout(IMPORT_BUDGET_MS);

	const card = await openData("import");
	await chooseProvider(card, "bitwarden");
	await uploadExport(card, sharedFixture.bitwardenJson);
	// The export carries four folders; the empty one is left out.
	await expectFound(card, {
		vaults: [
			{ name: "Test", items: 1 },
			{ name: "Test 2", items: 2 },
			{ name: "No Folder", items: 3 },
		],
		warnings: [
			uiText("vaults_import_warning_linked_field_skipped", {
				title: "Figma",
				fieldName: "link",
			}),
			uiText("vaults_import_warning_unsupported_item_type", {
				title: "Test SSH",
				sourceCategory: "ssh-key",
			}),
		],
	});
	await confirmImport(card, { items: 6, vaults: 3 });

	await expectImportedVaultItems("Test", ["Kreditkarte"]);
	await expectImportedVaultItems("Test 2", ["Figma", "GitHub"].sort());
	await expectImportedVaultItems(
		"No Folder",
		["Ada", "Google", "Test Notiz"].sort(),
	);
});

test("the same Bitwarden vault as .csv goes into the Vaults with the same names", async () => {
	test.setTimeout(IMPORT_BUDGET_MS);

	const card = await openData("import");
	await chooseProvider(card, "bitwarden");
	await uploadExport(card, sharedFixture.bitwardenCsv);
	// The CSV form of the same vault carries neither the SSH key nor the linked
	// field, so it is the provider's lossless path.
	await expectFound(card, {
		vaults: [
			{ name: "Test 2", items: 2, target: "Test 2" },
			{ name: "No Folder", items: 2, target: "No Folder" },
		],
		warnings: [],
	});
	await confirmImport(card, { items: 4, vaults: 2 });

	await expectImportedVaultItems("Test 2", [
		"Figma",
		"Figma",
		"GitHub",
		"GitHub",
	]);
	await expectImportedVaultItems("No Folder", [
		"Ada",
		"Google",
		"Google",
		"Test Notiz",
		"Test Notiz",
	]);
});

test("a Chrome .csv import puts every row, duplicates included, into one vault", async () => {
	test.setTimeout(IMPORT_BUDGET_MS);
	const vaultName = uiText("vaults_import_source_vault_chrome_passwords");

	const card = await openData("import");
	await chooseProvider(card, "chrome");
	await uploadExport(card, sharedFixture.chromeCsv);
	await expectFound(card, {
		vaults: [{ name: vaultName, items: 4 }],
		warnings: [],
	});
	await confirmImport(card, { items: 4, vaults: 1 });

	// Chrome writes one row per affiliated domain, so "example.com" arrives twice
	// and both rows have to survive as separate items.
	await expectImportedVaultItems(vaultName, [
		"example.com",
		"example.com",
		"example.org",
		"other.org",
	]);
});

test("a Firefox .csv import skips the Sync account entry and says so", async () => {
	test.setTimeout(IMPORT_BUDGET_MS);

	const card = await openData("import");
	await chooseProvider(card, "firefox");
	await uploadExport(card, sharedFixture.firefoxCsv);
	await expectFound(card, {
		vaults: [{ name: "Firefox", items: 9 }],
		warnings: [uiText("vaults_import_warning_sync_account_skipped")],
	});
	await confirmImport(card, { items: 9, vaults: 1 });

	await expectImportedVaultItems(
		"Firefox",
		[
			"github.com",
			"konto.example.de",
			"example.org",
			"quote.example.com",
			"intranet.example.com",
			"www7.example.com:8080",
			"portal.example.com",
			"legacy.example.net",
			"file://",
		].sort(),
	);
});

test("a KeePassXC .csv import turns every group path into its own vault", async () => {
	test.setTimeout(IMPORT_BUDGET_MS);
	const names = [
		uiText("vaults_import_source_vault_no_group"),
		"Work",
		"Work/Servers",
		"Persönliche Konten",
		"Finance",
		"Recycle Bin",
	];

	const card = await openData("import");
	await chooseProvider(card, "keepassxc");
	await uploadExport(card, sharedFixture.keepassxcCsv);
	const rows = card.getByTestId("import-vault");
	await expect(rows).toHaveCount(names.length);
	for (const [index, name] of names.entries())
		await expect(rows.nth(index)).toContainText(name);
	await card.getByRole("button", { name: uiText("ui_show") }).click();
	await expect(
		card.getByTestId("import-warnings").getByRole("listitem"),
	).toHaveText([
		uiText("vaults_import_warning_invalid_item", {
			itemNumber: 4,
			vaultName: "Work",
		}),
		uiText("vaults_import_warning_totp_settings_unsupported", {
			title: "Steam",
		}),
	]);
	await confirmImport(card, { items: 9, vaults: 6 });

	// The group path is kept verbatim as a vault name, and the recycle bin is an
	// ordinary group rather than something the import drops.
	await expectImportedVaultItems("Work/Servers", ["db-primary"]);
	await expectImportedVaultItems("Recycle Bin", ["Old Forum"]);
	await expectImportedVaultItems(
		"Persönliche Konten",
		["Kontoauszug", "WLAN Codes"].sort(),
	);
});

test("an import can be held, and nobody ends it by accident", async () => {
	test.setTimeout(IMPORT_BUDGET_MS);
	const count = 1500;
	const filePath = `${scratchDir}/many.csv`;
	const rows = Array.from(
		{ length: count },
		(_, index) =>
			`many${index}.example,https://many${index}.example,me,pw-${index},`,
	);
	await writeFile(
		filePath,
		["name,url,username,password,note", ...rows].join("\n"),
	);
	const card = await openData("import");
	await chooseProvider(card, "chrome");
	await uploadExport(card, filePath);
	await card.getByTestId("import-confirm-button").click();
	await card
		.getByRole("button", { name: uiText("import_hold"), exact: true })
		.click();
	const goOn = card.getByRole("button", { name: uiText("import_go_on") });
	await expect(goOn).toBeVisible({ timeout: VAULT_READY_TIMEOUT_MS });

	// The search takes the place of the page, and another page does so too.
	const question = page.getByTestId("loss-question");
	const stay = question.getByRole("button", { name: uiText("import_stay") });
	await page.locator('.app-header nav a[href="/vaults"]').click();
	await expect(question).toContainText(uiText("import_leave_question"));
	await stay.click();
	await page.keyboard.press("Escape");
	await expect(card).toBeHidden();
	await page.getByRole("combobox", { name: uiText("search") }).fill("many");
	await expect(question).toContainText(uiText("import_leave_question"));
	await stay.click();

	// The other settings do not disturb it.
	await openSetting(page, "export");
	await expect(question).toBeHidden();
	await openSetting(page, "import");
	await goOn.click();
	const done = card.getByTestId("import-done");
	await expect(done.getByRole("status")).toContainText(
		count.toLocaleString("en"),
		{ timeout: VAULT_READY_TIMEOUT_MS },
	);
	await expect(card.getByTestId("import-failures")).toHaveCount(0);
	// Now there is nothing to lose any more.
	await done.getByRole("button", { name: uiText("import_to_items") }).click();
	await page.waitForURL((url) => url.pathname === "/vaults");
});

/** Rows of a Bitwarden export: a folder with Items, each with this title in front of its number. */
const bitwardenRows = (folder: string, count: number, title: string) =>
	Array.from(
		{ length: count },
		(_, index) =>
			`${folder},,login,${title} ${index + 1},,,0,https://example.com,lena,pw-${index},`,
	);

test("short forms go from the titles to the Vaults, and an import whose page closed goes on without duplicates", async () => {
	test.setTimeout(IMPORT_BUDGET_MS);
	const lindenhof = `Lindenhof ${suffix}`;
	const sonnleitner = `Sonnleitner ${suffix}`;
	const club = `Verein ${suffix}`;
	const filePath = `${scratchDir}/company.csv`;
	await writeFile(
		filePath,
		[
			"folder,favorite,type,name,notes,fields,reprompt,login_uri,login_username,login_password,login_totp",
			...bitwardenRows(lindenhof, 450, "LX · Lindenhof - Basic Auth"),
			...bitwardenRows(sonnleitner, 5, "WS - Webmail"),
			...bitwardenRows(club, 5, "Kasse"),
		].join("\n"),
	);

	// A tab of its own, because it is closed in the middle.
	const owner = generateTestUser();
	const context = await page.context().browser()?.newContext();
	if (!context) throw new Error("There is no browser.");
	try {
		const first = await context.newPage();
		await signUp(first, owner);
		await openSettings(first);
		const card = await openSetting(first, "import");
		await chooseProvider(card, "bitwarden");
		await uploadExport(card, filePath);
		await card.getByTestId("import-confirm-button").click();
		const asking = card.getByTestId("import-short-forms");
		await expect(asking).toContainText(
			uiText("import_short_forms_in", { count: 2 }),
		);
		await asking
			.getByRole("button", {
				name: uiText("import_short_forms_all", { count: 2 }),
			})
			.click();
		await asking
			.getByRole("switch", {
				name: uiText("import_short_form_take", { vault: sonnleitner }),
			})
			.click();
		// Core has all parts of the first Vault. The Server gets one, and the second is still on its way when
		// the page closes.
		let parts = 0;
		await first.route(/\/item-imports$/, async (route) => {
			parts += 1;
			if (parts === 1) await route.continue();
		});
		await asking.getByTestId("import-tidy-button").click();
		await expect.poll(() => parts, { timeout: VAULT_READY_TIMEOUT_MS }).toBe(2);
		await first.close();

		const second = await context.newPage();
		await second.goto("/settings");
		await second.locator("#password").fill(owner.password);
		await second.keyboard.press("Enter");
		await expect(settingsPage(second)).toBeVisible({
			timeout: VAULT_READY_TIMEOUT_MS,
		});
		const again = await openSetting(second, "import");
		// Core sends the rest without the page.
		await expect(again.getByTestId("import-begun")).toContainText(
			uiText("import_open", { done: 450, total: 460 }),
			{ timeout: VAULT_READY_TIMEOUT_MS },
		);
		await chooseProvider(again, "bitwarden");
		await again.getByTestId("import-file-input").setInputFiles(filePath);
		await expect(again).toContainText(uiText("import_before_text"));
		await again
			.getByRole("button", { name: uiText("import_go_on") })
			.click({ timeout: VAULT_READY_TIMEOUT_MS });
		const done = again.getByTestId("import-done");
		await expect(done.getByRole("status")).toContainText(
			uiText("import_done", { count: 460, vaults: 3 }),
			{ timeout: VAULT_READY_TIMEOUT_MS },
		);
		await expect(done.getByRole("status")).toContainText(
			uiText("import_done_short_form"),
		);
		await expect(again.getByTestId("import-failures")).toHaveCount(0);

		// Every Item once, and only the first Vault was tidied up.
		const vaults = await second.evaluate(async () => {
			const place = "/src/lib/runtime.ts";
			const { runtimeClient } = await import(/* @vite-ignore */ place);
			const accountId = runtimeClient.resolveAccount();
			const { value } = runtimeClient.items(accountId).getSnapshot();
			return value.vaults.map(
				(vault: { vaultId: string; name: string; shortForm?: string }) => ({
					name: vault.name,
					shortForm: vault.shortForm ?? null,
					titles: value.items
						.filter(
							(item: { vaultId: string }) => item.vaultId === vault.vaultId,
						)
						.map(
							(item: { data: { data: { title: string } } }) =>
								item.data.data.title,
						)
						.sort(),
				}),
			);
		});
		const numbered = (count: number, title: string) =>
			Array.from(
				{ length: count },
				(_, index) => `${title} ${index + 1}`,
			).sort();
		for (const expected of [
			{
				name: lindenhof,
				shortForm: "LX",
				titles: numbered(450, "Lindenhof - Basic Auth"),
			},
			{
				name: sonnleitner,
				shortForm: null,
				titles: numbered(5, "WS - Webmail"),
			},
			{ name: club, shortForm: null, titles: numbered(5, "Kasse") },
		])
			expect(
				vaults.filter(({ name }: { name: string }) => name === expected.name),
			).toEqual([expected]);

		// The short form and a word are enough to find one.
		await second
			.getByRole("combobox", { name: uiText("search") })
			.fill("lx basic 449");
		await expect(
			second.getByText("Lindenhof - Basic Auth 449", { exact: true }).first(),
		).toBeVisible();
	} finally {
		await context.close();
	}
});

test("a held import asks again when others can see its Vault since, and sends nothing there before the answer", async () => {
	test.setTimeout(IMPORT_BUDGET_MS);
	const archive = `Archive ${suffix}`;
	const office = `Office ${suffix}`;
	await openAllItems(page);
	const officeId = await createVault(page, office);
	const filePath = `${scratchDir}/office.csv`;
	await writeFile(
		filePath,
		[
			"folder,favorite,type,name,notes,fields,reprompt,login_uri,login_username,login_password,login_totp",
			...bitwardenRows(archive, 1, "Old"),
			...bitwardenRows(office, 2, "New"),
		].join("\n"),
	);
	const sentTo: string[] = [];
	let answer = () => {};
	const isHeld = new Promise<void>((resolve) => {
		answer = resolve;
	});
	await page.route(/\/item-imports$/, async (route) => {
		sentTo.push(route.request().url());
		await isHeld;
		await route.continue();
	});

	const card = await openData("import");
	await chooseProvider(card, "bitwarden");
	await uploadExport(card, filePath);
	await card.getByTestId("import-confirm-button").click();
	await expect.poll(() => sentTo.length).toBe(1);
	await card
		.getByRole("button", { name: uiText("import_hold"), exact: true })
		.click();
	const goOn = card.getByRole("button", { name: uiText("import_go_on") });
	await expect(goOn).toBeVisible({ timeout: VAULT_READY_TIMEOUT_MS });
	answer();
	// On another Device, because whoever leaves this page ends the import.
	await page.evaluate(async (vaultId) => {
		const place = "/src/lib/runtime.ts";
		const { runtimeClient } = await import(/* @vite-ignore */ place);
		const accountId = runtimeClient.resolveAccount();
		await runtimeClient.convertVaultType({
			accountId,
			vaultId,
			vaultType: "shared",
		});
		// This client can only ask about what it knows, and it hears of the change a moment after the Server has it.
		// Until then an import goes into the Vault without a question, like every Item that somebody writes there.
		const items = runtimeClient.items(accountId);
		await new Promise<void>((resolve) => {
			const look = () => {
				const shown = items.getSnapshot();
				if (shown.state !== "ready") return;
				const vault = shown.value.vaults.find(
					(it: { vaultId: string }) => it.vaultId === vaultId,
				);
				if (vault?.vaultType !== "team") return;
				leave();
				resolve();
			};
			const leave = items.subscribe(look);
			look();
		});
	}, officeId);

	await goOn.click();
	await expect(card).toContainText(uiText("import_target_changed"));
	await expect(card.getByTestId("import-vault")).toContainText([office]);
	expect(sentTo).toHaveLength(1);
	await goOn.click();
	const done = card.getByTestId("import-done");
	await expect(done.getByRole("status")).toContainText(
		uiText("import_done", { count: 3, vaults: 2 }),
		{ timeout: VAULT_READY_TIMEOUT_MS },
	);
	expect(sentTo.filter((url) => url.includes(officeId))).toEqual([]);
	await page.unroute(/\/item-imports$/);
	await done.getByRole("button", { name: uiText("import_to_items") }).click();
});

test("the export of a Bitwarden organization becomes one Vault for each collection", async () => {
	test.setTimeout(IMPORT_BUDGET_MS);
	const filePath = `${scratchDir}/organization.json`;
	const login = (name: string, ...collectionIds: string[]) => ({
		type: 1,
		name,
		collectionIds,
		login: { username: "lena", password: "geheim" },
	});
	await writeFile(
		filePath,
		JSON.stringify({
			encrypted: false,
			collections: [
				{ id: "one", name: `Büro ${suffix}` },
				{ id: "two", name: `Server ${suffix}` },
			],
			items: [
				login("Drucker", "one"),
				login("Router", "one", "two"),
				login("Backup", "two"),
			],
		}),
	);
	const card = await openData("import");
	await chooseProvider(card, "bitwarden");
	await uploadExport(card, filePath);
	await expectFound(card, {
		vaults: [
			{ name: `Büro ${suffix}`, items: 2 },
			{ name: `Server ${suffix}`, items: 1 },
		],
		warnings: [
			uiText("vaults_import_warning_several_collections", {
				title: "Router",
				vaultName: `Büro ${suffix}`,
				others: `Server ${suffix}`,
			}),
		],
	});
	await card.getByTestId("import-confirm-button").click();
	const done = card.getByTestId("import-done");
	await expect(done).toContainText(uiText("import_next_share"), {
		timeout: VAULT_READY_TIMEOUT_MS,
	});
	await done.getByRole("button", { name: uiText("import_to_team") }).click();
	await page.waitForURL((url) => url.pathname === "/team");
});

test("an export that cannot be read is refused, and one without Items is empty", async () => {
	test.setTimeout(IMPORT_BUDGET_MS);
	const card = await openData("import");
	const otherApp = card.getByRole("button", {
		name: uiText("import_other_app"),
	});

	// Refused by its ending alone, before a byte of it is read.
	await chooseProvider(card, "1password-1pux");
	await uploadRejectedExport(
		card,
		sharedFixture.firefoxCsv,
		uiText("vaults_import_error_unsupported_file_type", { format: ".1pux" }),
	);

	// The right ending for the wrong app: a Chrome export has none of the
	// columns Firefox requires, and the message names every missing one.
	await otherApp.click();
	await chooseProvider(card, "firefox");
	await uploadRejectedExport(
		card,
		sharedFixture.chromeCsv,
		uiText("vaults_import_error_csv_missing_header", {
			headers:
				"httpRealm, formActionOrigin, guid, timeCreated, timeLastUsed, timePasswordChanged",
		}),
	);

	// Without a header the first row can contain a password. Even a repeated value stays private.
	await otherApp.click();
	await chooseProvider(card, "safari");
	await card.getByTestId("import-file-input").setInputFiles({
		name: "missing-header.csv",
		mimeType: "text/csv",
		buffer: Buffer.from("site,url,PRIVATE_MARKER,PRIVATE_MARKER"),
	});
	await expect(card.getByTestId("import-error")).toHaveText(
		uiText("vaults_import_error_csv_duplicate_header"),
	);
	await expect(card).not.toContainText("PRIVATE_MARKER");

	// An account-restricted Bitwarden export parses as JSON but cannot be read, and the
	// provider says which export to take instead.
	await otherApp.click();
	await chooseProvider(card, "bitwarden");
	await uploadRejectedExport(
		card,
		localFixture.bitwardenEncryptedJson,
		uiText("vaults_import_error_bitwarden_encrypted_export_unsupported"),
	);

	const emptyPath = `${scratchDir}/empty.csv`;
	await writeFile(emptyPath, "name,url,username,password,note\n");
	await otherApp.click();
	await chooseProvider(card, "chrome");
	await card.getByTestId("import-file-input").setInputFiles(emptyPath);
	await expect(card).toContainText(uiText("import_nothing"));
	await page.keyboard.press("Escape");
	await expect(card).toBeHidden();
});

test("optional imported fields and favorites survive UI edits and a real export in all five categories", async () => {
	test.setTimeout(IMPORT_BUDGET_MS);
	const vaultName = `Field preservation ${suffix}`;
	const common = {
		notes: "Imported extra notes",
		tags: ["imported-extra"],
		customFields: [
			{
				id: "extra",
				label: "Imported extra",
				value: "retained value",
				type: "text" as const,
			},
		],
	};
	const inputs: VaultExportPayload["items"] = [
		{
			category: "login",
			data: {
				...common,
				title: "Extended Login",
				username: "alice",
				password: "current",
				passwordHistory: [
					{ password: "older", changedAt: "2026-01-01T00:00:00Z" },
				],
				url: "https://example.test",
				urls: ["https://other.example.test"],
			},
		},
		{
			category: "secure-note",
			data: { ...common, title: "Extended Note", note: "Private note body" },
		},
		{
			category: "credit-card",
			data: {
				...common,
				title: "Extended Card",
				cardNumber: "4111111111111111",
				billingAddress: "Imported billing address",
			},
		},
		{
			category: "identity",
			data: {
				...common,
				title: "Extended Identity",
				firstName: "Alice",
				middleName: "Imported middle",
				passportNumber: "Imported passport",
				driversLicense: "Imported license",
			},
		},
		{
			category: "totp",
			data: {
				...common,
				title: "Extended Authenticator",
				totpSecret: "JBSWY3DPEHPK3PXP",
				totpAlgorithm: "SHA256",
				totpDigits: 8,
				totpPeriod: 60,
				totpIssuer: "Imported issuer",
				totpAccountName: "alice",
			},
		},
	].map((entry, index) => ({
		...entry,
		id: `extended-${index}`,
		vaultId: "extended-vault",
		favorite: true,
		createdAt: "2026-01-01T00:00:00Z",
		updatedAt: "2026-01-01T00:00:00Z",
	})) as VaultExportPayload["items"];
	const payload: VaultExportPayload = {
		version: "1",
		exportDate: "2026-01-01T00:00:00Z",
		exportedBy: { email: "import@example.test" },
		vaults: [{ id: "extended-vault", name: vaultName, type: "personal" }],
		items: inputs,
		metadata: { totalItems: 5, totalVaults: 1 },
	};
	const zip = new JSZip();
	zip.file("export.json", JSON.stringify(payload));
	const fixturePath = `${scratchDir}/extended-fields.bttrx`;
	await writeFile(fixturePath, await zip.generateAsync({ type: "nodebuffer" }));
	const card = await openData("import");
	await chooseProvider(card, "bittery-bttrx");
	await uploadExport(card, fixturePath);
	await confirmImport(card, { items: 5, vaults: 1 });
	await expectImportedVaultItems(
		vaultName,
		inputs.map((item) => item.data.title),
	);
	for (const item of inputs) {
		await openItem(page, item.data.title);
		await editItem(page, (form) =>
			form.locator("#title").fill(`${item.data.title} edited`),
		);
		await expect(itemRow(page, `${item.data.title} edited`)).toBeVisible();
	}
	const exportedPath = await downloadExport("edited-fields");
	const exported = await readBttrxPayload(exportedPath);
	const exportedVault = exported.vaults.find(
		(vault) => vault.name === vaultName,
	);
	expect(exportedVault).toBeDefined();
	const actual = exported.items.filter(
		(item) => item.vaultId === exportedVault?.id,
	);
	expect(actual).toHaveLength(5);
	for (const input of inputs) {
		const item = actual.find(
			(entry) => entry.data.title === `${input.data.title} edited`,
		);
		expect(item).toMatchObject({
			category: input.category,
			favorite: true,
			data: { ...input.data, title: `${input.data.title} edited` },
		});
	}
});

test("an export of one Vault holds nothing of another one, no file and nothing from the Trash", async () => {
	test.setTimeout(IMPORT_BUDGET_MS);
	const title = `Same name ${suffix}`;
	const fill =
		(username: string, name = title) =>
		async (sheet: Locator) => {
			await sheet.locator("#title").fill(name);
			await sheet.locator("#username").fill(username);
		};
	// The test before leaves the settings open, and they have a column of their own.
	await openAllItems(page);
	await createVault(page, `Customer A ${suffix}`);
	await createItem(page, "login", fill("only-a"));
	await attachFile(page, "contract-a.txt", Buffer.from("only for A"));
	const vaultName = `Customer B ${suffix}`;
	const vaultId = await createVault(page, vaultName);
	const itemId = await createItem(page, "login", fill("only-b"));
	const gone = `Deleted ${suffix}`;
	await createItem(page, "login", fill("deleted-b", gone));
	await trashItem(page, gone);

	const archivePath = await downloadExport("one-vault", async (card) => {
		await card
			.getByRole("button", { name: uiText("vaults"), exact: true })
			.click();
		await page.getByRole("option", { name: vaultName }).click();
		await page
			.getByRole("button", { name: uiText("apply"), exact: true })
			.click();
		await expect(card.getByTestId("export-confirm-button")).toHaveText(
			uiText("vault_download_one"),
		);
	});
	const { vaults, items } = await readBttrxPayload(archivePath);
	expect(vaults.map(({ id }) => id)).toEqual([vaultId]);
	expect(items).toMatchObject([
		{ id: itemId, vaultId, data: { title, username: "only-b" } },
	]);
	const archive = await JSZip.loadAsync(await readFile(archivePath));
	expect(Object.keys(archive.files)).toEqual(["export.json"]);
});

test("a password-protected Bitwarden export can be opened again after a wrong password", async () => {
	test.setTimeout(IMPORT_BUDGET_MS);
	const card = await openData("import");
	await chooseProvider(card, "bitwarden");
	await card
		.getByTestId("import-file-input")
		.setInputFiles(sharedFixture.bitwardenPassword);
	await card.locator("#import-password").fill("incorrect");
	await card.getByTestId("import-unlock").click();
	await expect(card.getByTestId("import-error")).toHaveText(
		uiText("import_unlock_failed"),
		{ timeout: VAULT_READY_TIMEOUT_MS },
	);
	await expect(card.locator("#import-password")).toHaveValue("");
	await card.locator("#import-password").fill("fixture");
	await card.getByTestId("import-unlock").click();
	await expect(card.getByTestId("import-found")).toBeVisible({
		timeout: VAULT_READY_TIMEOUT_MS,
	});
	await card.getByTestId("import-confirm-button").click();
	await expect(card.getByTestId("import-done")).toContainText(
		uiText("import_done_one"),
		{ timeout: VAULT_READY_TIMEOUT_MS },
	);
	await card.getByRole("button", { name: uiText("import_to_items") }).click();
	await openImportedVault(uiText("vaults_import_source_vault_no_folder"));
	await expect(itemRow(page, "Example account")).toBeVisible();
});

test("KeePassXC opens locally and imports the attachment into its own item", async () => {
	test.setTimeout(IMPORT_BUDGET_MS);
	const card = await openData("import");
	await chooseProvider(card, "kdbx");
	await card.getByTestId("import-file-input").setInputFiles(sharedFixture.kdbx);
	await card.locator("#import-password").fill("fixture");
	await card.getByTestId("import-unlock").click();
	await expect(card.getByTestId("import-found")).toBeVisible({
		timeout: VAULT_READY_TIMEOUT_MS,
	});
	await expect(card).toContainText(uiText("import_files_found", { count: 1 }));
	await expect(card.getByTestId("import-vault")).toHaveCount(5);
	await confirmImport(card, { items: 8, vaults: 5 });
	await openImportedVault(uiText("vaults_import_source_vault_no_group"));
	const attachment = page.getByRole("button", {
		name: uiText("item_file_download", { name: "test.txt" }),
	});
	const matches = itemRow(page, "Router Admin");
	await expect(matches.first()).toBeVisible();
	for (const row of await matches.all()) {
		await row.click();
		if (await attachment.isVisible()) break;
	}
	await expect(attachment).toBeVisible();
	const downloading = page.waitForEvent("download");
	await attachment.click();
	const download = await downloading;
	expect(await readFile(await download.path(), "utf8")).toBe(
		"Synthetic attachment\n",
	);
});

for (const [provider, file, items, vaults] of [
	["safari", "safari.csv", 2, 1],
	["1password-csv", "1password-csv.csv", 1, 1],
	["lastpass", "lastpass.csv", 2, 2],
	["keepass1", "keepass1.csv", 1, 1],
	["nordpass", "nordpass.csv", 4, 1],
	["dashlane", "dashlane.zip", 6, 2],
] as const) {
	test(`the ${provider} export reaches the shared preview and saves its items`, async () => {
		const card = await openData("import");
		await chooseProvider(card, provider);
		await uploadExport(card, sharedFixture.provider(file));
		await expect(card.getByTestId("import-vault")).toHaveCount(vaults);
		await confirmImport(card, { items, vaults });
	});
}
