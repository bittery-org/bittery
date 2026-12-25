import { afterEach, expect, test } from "bun:test";
import { act } from "@testing-library/react";
import {
	cleanup,
	fireEvent,
	openAccounts,
	screen,
	vault,
} from "../testing/open-account";
import type { Importing } from "./use-import";

const { ItemsProvider } = await import("../items/items-provider");
const { Found } = await import("./import-steps");
const { useImport } = await import("./use-import");
afterEach(cleanup);

/** The page of an import from Bitwarden, with one Item in each of these folders. */
async function pageWith(
	folders: readonly string[],
	...vaults: Parameters<typeof vault>[]
) {
	const account = await openAccounts("ada");
	const show = (...now: Parameters<typeof vault>[]) =>
		account.show(
			now.map((each) => vault(...each)),
			[],
		);
	await show(...vaults);
	let importing: Importing | undefined;
	function Page() {
		importing = useImport();
		const { state, targets, setTarget } = importing;
		return state.at === "found" ? (
			<Found
				{...state}
				targets={targets}
				suggestionCount={0}
				onTarget={setTarget}
				onNext={() => {}}
				onStart={() => {}}
				onBack={() => {}}
			/>
		) : null;
	}
	account.render(
		<ItemsProvider>
			<Page />
		</ItemsProvider>,
	);
	const rows = [
		"folder,favorite,type,name,notes,fields,reprompt,login_uri,login_username,login_password,login_totp",
		...folders.map((name) => `${name},0,login,Shop,,,0,,ada,Example-1,`),
	];
	await act(async () =>
		importing?.read(new File([rows.join("\n")], "own.csv"), "bitwarden"),
	);
	return {
		show,
		targets: () => Object.values(importing?.targets ?? {}),
		choose: (vaultId: string) =>
			act(async () => {
				const [first = ""] = Object.keys(importing?.targets ?? {});
				importing?.setTarget(first, vaultId);
			}),
	};
}

const office = (vaultId: string, more: object = {}): [string, object] => [
	vaultId,
	{ name: "Office", ...more },
];
const shared = { vaultType: "team", role: "member" };
const NINE = ["Office", ..."abcdefgh"];

test("a Vault that other people see is never chosen in advance", async () => {
	const page = await pageWith(NINE, office("team", shared));
	expect(page.targets()).not.toContain("team");
});

test("one Vault of their own with this name is what somebody means, and two are a question", async () => {
	const page = await pageWith(
		["Office"],
		office("team", shared),
		office("own"),
	);
	expect(page.targets()).toEqual(["own"]);
	await page.show(office("own"), office("other"));
	expect(page.targets()).toEqual([null]);
});

test("what other people see or could see stays in sight, however many Vaults there are", async () => {
	const page = await pageWith(NINE, office("team", shared), [
		"club",
		{ name: "Club", ...shared },
	]);
	const names = () =>
		screen.queryAllByTestId("import-vault").map((row) => row.textContent);
	expect(names()).toEqual([expect.stringMatching(/^Office.*New vault/)]);
	await page.choose("club");
	expect(names()).toEqual([expect.stringMatching(/^Office.*Club/)]);
	fireEvent.click(screen.getByText(/all 9/i));
	expect(names()).toHaveLength(9);
});

test("a Vault that becomes a shared one before the start is a new question", async () => {
	const page = await pageWith(["Office"], office("own"), ["home", {}]);
	expect(page.targets()).toEqual(["own"]);
	await page.choose("home");
	expect(page.targets()).toEqual(["home"]);
	await page.show(["home", { vaultType: "team" }], office("own", shared));
	expect(page.targets()).toEqual([null]);
});
