import { afterEach, expect, test } from "bun:test";
import type { OperationProjection } from "@bittery/client-runtime/protocol";
import { act } from "@testing-library/react";
import {
	cleanup,
	fireEvent,
	login,
	openAccounts,
	screen,
	vault,
} from "../testing/open-account";
import type { Importing } from "./use-import";

const { ItemsProvider } = await import("../items/items-provider");
const { Done, Found, Running } = await import("./import-steps");
const { useImport } = await import("./use-import");
afterEach(cleanup);
Object.defineProperty(navigator, "locks", {
	value: {
		request: (_name: string, _how: object, work: (lock: object) => unknown) =>
			work({}),
	},
});

/** The page of an import from Bitwarden, with one Item in each of these folders, or with these. */
async function pageWith(
	folders: readonly (string | [name: string, titles: string[]])[],
	...before: Parameters<typeof vault>[]
) {
	let vaults = before;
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
		const { state, targets, setTarget, hold, goOn } = importing;
		if (state.at === "done") return <Done {...state} />;
		if (state.at === "running")
			return (
				<Running
					{...state}
					targets={targets}
					onTarget={setTarget}
					onHold={hold}
					onGoOn={goOn}
					onStartOver={() => {}}
				/>
			);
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
	const preview = folders.map((folder, index) => {
		const [name, titles] =
			typeof folder === "string" ? [folder, ["Shop"]] : folder;
		return {
			id: `folder-${index}`,
			name,
			nameCode: null,
			files: [],
			items: titles.map((title) => ({
				favorite: false,
				draft: {
					category: "login" as const,
					data: { title, username: "ada", password: "Example-1" },
				},
			})),
		};
	});
	const { transport } = account;
	const operations: OperationProjection[] = [];
	/** The short forms that new Vaults got. */
	const shortForms: Record<string, unknown> = {};
	/** What went to which Vault. */
	const batches: { vaultId: string; titles: string[] }[] = [];
	/** Core takes everything that the import gives it, as long as there is something. */
	const work = async (onBatch: () => void = () => {}) => {
		for (let turn = 0; turn < 30; turn += 1) {
			await act(async () => {
				const value = { accountId: "ada", replicaRevision: "1", operations };
				transport.publish({ type: "operations", value });
				await new Promise((done) => setTimeout(done));
			});
			const [asked] = transport.pendingRequests();
			const accepted = {
				operationId: `operation-${operations.length}`,
				replicaRevision: "1",
			};
			if (asked?.request.type === "createVault") {
				const { name, shortForm } = asked.request;
				const vaultId = `new ${name}`;
				shortForms[vaultId] = shortForm;
				vaults = [...vaults, [vaultId, { name }]];
				await show(...vaults);
				await account.answer({
					type: "succeeded",
					value: { type: "vaultCreationAccepted", vaultId, ...accepted },
				});
			}
			if (asked?.request.type === "updateVault")
				await account.answer({
					type: "succeeded",
					value: {
						type: "vaultUpdateAccepted",
						vaultId: asked.request.vaultId,
						...accepted,
					},
				});
			if (asked?.request.type === "planImportBatch") {
				await account.answer({
					type: "succeeded",
					value: {
						type: "importBatchPlanned",
						action: "send",
						itemIds: Array.from({ length: asked.request.count }, (_, i) =>
							String(i),
						),
						reservation: "sealed",
						operationId: accepted.operationId,
					},
				});
			}
			if (asked?.request.type === "importItems") {
				const { vaultId, items } = asked.request;
				const titles = items.map(({ draft }) => draft.data.title);
				batches.push({ vaultId, titles });
				operations.push({
					operationId: accepted.operationId,
					kind: "importItems",
					resolution: "applied",
					importedCount: items.length,
					rejectionCode: null,
				});
				onBatch();
				await account.answer({
					type: "succeeded",
					value: {
						type: "importBatchAccepted",
						vaultId,
						itemIds: titles,
						...accepted,
					},
				});
			}
		}
	};
	await act(async () => {
		const reading = importing?.read(
			new File(["selection"], "own.csv"),
			"bitwarden",
		);
		transport.answer({
			type: "succeeded",
			value: {
				type: "importOpened",
				result: {
					type: "preview",
					hash: "file",
					vaults: preview,
					warnings: [],
					isShared: false,
				},
			},
		});
		await reading;
	});
	return {
		show: (...now: typeof vaults) => {
			vaults = now;
			return show(...now);
		},
		showItems: (...items: ReturnType<typeof login>[]) =>
			account.show(
				vaults.map((each) => vault(...each)),
				items,
			),
		batches,
		shortForms,
		targets: () => Object.values(importing?.targets ?? {}),
		suggestions: () =>
			importing?.suggestions.map(({ shortForm }) => shortForm) ?? [],
		choose: (vaultId: string, folder = 0) =>
			act(async () => {
				const sourceId = Object.keys(importing?.targets ?? {})[folder] ?? "";
				importing?.setTarget(sourceId, vaultId);
			}),
		start: async (tidies: boolean) => {
			act(() => importing?.start(tidies));
			await work();
		},
		/** Somebody holds it once the first batch is on its way. */
		startAndHold: async (tidies = false) => {
			act(() => importing?.start(tidies));
			await work(() => importing?.hold());
		},
		goOn: async () => {
			fireEvent.click(screen.getByText("Continue"));
			await work();
		},
	};
}

const office = (vaultId: string, more: object = {}): [string, object] => [
	vaultId,
	{ name: "Office", ...more },
];
const shared = { vaultType: "team", role: "member" };
const NINE = ["Office", ..."abcdefgh"];
/** The Vaults of the file that somebody can choose a target for. */
const names = () =>
	screen.queryAllByTestId("import-vault").map((row) => row.textContent);

test("only titles in the chosen Vault are flagged and both Items are kept", async () => {
	const page = await pageWith(["Office"], office("own"), ["home"]);
	await page.showItems(login("SHOP", "own"), login("Bank", "home"));
	expect(screen.getByText(/1 item has the same title/)).toBeTruthy();
	await page.choose("home");
	expect(screen.queryByText(/same title/)).toBeNull();
	await page.choose("own");
	await page.start(false);
	expect(page.batches).toEqual([{ vaultId: "own", titles: ["Shop"] }]);
});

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

test("what is left of a held import goes to no Vault that others see since, unless somebody says so", async () => {
	for (const goesThere of [false, true]) {
		const home: [string, object] = ["home", { name: "Home" }];
		const page = await pageWith(["Home", "Office"], home, office("own"));
		expect(page.targets()).toEqual(["home", "own"]);
		await page.startAndHold();
		await page.show(home, office("own", { vaultType: "team" }));
		expect(names()).toEqual([]);

		await page.goOn();
		expect(page.batches).toEqual([{ vaultId: "home", titles: ["Shop"] }]);
		expect(names()).toEqual([
			expect.stringMatching(/^Office1 item.*New vault/),
		]);
		if (goesThere) await page.choose("own", 1);
		await page.goOn();
		expect(page.batches.map(({ vaultId }) => vaultId)).toEqual([
			"home",
			goesThere ? "own" : "new Office",
		]);
		expect(screen.getByTestId("import-done").textContent).toContain("2 items");
		cleanup();
		localStorage.clear();
	}
});

/** A folder whose titles all begin with its short form. */
const titled = (shortForm: string): [string, string[]] => [
	shortForm,
	Array.from({ length: 5 }, (_, index) => `${shortForm} - Shop ${index}`),
];

test("a new Vault for the rest gets the short form that its titles have lost", async () => {
	const home: [string, object] = ["home", { name: "Home" }];
	const own = (more: object = {}): [string, object] => [
		"own",
		{ name: "AB", ...more },
	];
	const page = await pageWith(["Home", titled("AB")], home, own());
	await page.startAndHold(true);
	await page.show(home, own({ shortForm: "AB", vaultType: "team" }));
	await page.goOn();
	await page.goOn();
	expect(page.batches.at(-1)).toEqual({
		vaultId: "new AB",
		titles: ["Shop 0", "Shop 1", "Shop 2", "Shop 3", "Shop 4"],
	});
	expect(page.shortForms).toEqual({ "new AB": "AB" });
});

test("two folders with a short form each keep it in their titles if they go to the same Vault", async () => {
	const page = await pageWith([titled("AB"), titled("CD")], office("own"));
	expect(page.suggestions()).toEqual(["AB", "CD"]);
	await page.choose("own", 0);
	expect(page.suggestions()).toEqual(["AB", "CD"]);
	await page.choose("own", 1);
	expect(page.suggestions()).toEqual([]);
	await page.start(true);
	expect(page.batches.flatMap(({ titles }) => titles)).toEqual([
		...titled("AB")[1],
		...titled("CD")[1],
	]);
});
