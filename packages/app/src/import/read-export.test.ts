import { expect, test } from "bun:test";
import { m } from "@bittery/i18n/paraglide/messages";
import type { SharedItemPayload } from "@bittery/shared/types";
import { draftOf, itemDataOf } from "../items/entry/draft";
import { mergeRuntimeItemDraft } from "../runtime/use-runtime-item-mutations";
import { rowsOf } from "../shared-link/shared-rows";
import { readExport } from "./read-export";

test("an oversized selection never enters the native file bridge", async () => {
	// File sizes are available without reading any bytes.
	const part = { name: "credentials.csv", size: 32 * 1024 * 1024 } as File;
	await expect(
		readExport(
			part,
			"dashlane",
			{
				openImport: async () => {
					throw new Error("unexpected file transfer");
				},
			},
			"account",
			[new File(["x"], "payments.csv")],
		),
	).rejects.toThrow("import-limit");
});

test("the selected files and lengths reach Core in order and each attachment stays on its Item", async () => {
	const exported = await readExport(
		new File(["ä"], "one.csv"),
		"dashlane",
		{
			openImport: async (input, source) => {
				expect(input.sources).toEqual([
					{ name: "one.csv", size: 2 },
					{ name: "two.csv", size: 1 },
				]);
				expect(await source.text()).toBe("äz");
				return {
					type: "preview",
					hash: "selection",
					warnings: [],
					isShared: false,
					vaults: [
						{
							id: "v",
							name: "Home",
							nameCode: null,
							items: [
								{
									draft: { category: "login", data: { title: "Shop" } },
									favorite: true,
								},
							],
							files: [
								{
									item: 0,
									name: "contract.pdf",
									contentType: "application/pdf",
									source: { type: "inline", base64: btoa("first") },
								},
								{
									item: 0,
									name: "film.mov",
									contentType: "video/quicktime",
									source: { type: "inline", base64: "AAD+/w==" },
								},
							],
						},
					],
				};
			},
		},
		"account",
		[new File(["z"], "two.csv")],
	);
	expect(exported.itemCount).toBe(1);
	expect(exported.vaults[0]?.items[0]?.favorite).toBe(true);
	const files = exported.vaults[0]?.files?.get(0) ?? [];
	expect(files.map((f) => f.name)).toEqual(["contract.pdf", "film.mov"]);
	expect(files[0]?.type).toBe("application/pdf");
	expect(await files[0]?.text()).toBe("first");
	expect(await files[1]?.arrayBuffer()).toEqual(
		new Uint8Array([0, 0, 254, 255]).buffer,
	);
});

test("a link shows only the current text after editing an imported note", () => {
	const data = { title: "Shop", note: "Before" };
	const form = draftOf("secure-note", "home", data as never);
	const written = itemDataOf({
		...form,
		text: { ...form.text, note: "After" },
	});
	const projection = { data: { category: "secure-note", data } };
	const changed = mergeRuntimeItemDraft(projection as never, written);
	const shared = { ...changed.data, category: "secure-note" };
	const rows = rowsOf(shared as SharedItemPayload, null, m);
	expect(rows.map(({ value }) => value)).toEqual(["After"]);
});
