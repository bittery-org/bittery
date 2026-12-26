import { afterEach, expect, test } from "bun:test";
import { cleanup, openAccounts } from "../testing/open-account";
import type { ImportReport } from "./import-run";

const { Done } = await import("./import-steps");
afterEach(cleanup);

/** What the page says after an import that ended like this. */
async function afterwards(report: Partial<ImportReport>) {
	const account = await openAccounts("mine");
	account.render(
		<Done
			isShared={false}
			report={{
				importedCount: 0,
				vaultCount: 1,
				shortFormCount: 0,
				failures: [],
				unclear: [],
				...report,
			}}
		/>,
	);
	const said = document.body.textContent ?? "";
	cleanup();
	await account.runtime.close();
	return {
		keep:
			said.includes("Keep the export file") ||
			said.includes("Keep the original file"),
		remove: said.includes("Delete any unencrypted export copies"),
	};
}

test("nobody is told to delete the file while it has something that Bittery has not", async () => {
	const some = [{ name: "Home", count: 1 }];
	expect(await afterwards({ importedCount: 2 })).toEqual({
		keep: false,
		remove: true,
	});
	expect(await afterwards({ importedCount: 2, failures: some })).toEqual({
		keep: true,
		remove: false,
	});
	expect(await afterwards({ failures: some })).toEqual({
		keep: true,
		remove: false,
	});
	expect(await afterwards({ importedCount: 2, missingFiles: 1 })).toEqual({
		keep: true,
		remove: false,
	});
	const open = await afterwards({ importedCount: 2, unclear: some });
	expect(open).toEqual({ keep: true, remove: false });
});
