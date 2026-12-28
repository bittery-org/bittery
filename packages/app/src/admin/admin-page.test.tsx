import { afterEach, expect, mock, test } from "bun:test";
import {
	cleanup,
	fireEvent,
	openAccounts,
	screen,
	vault,
} from "../testing/open-account";

const platform = await import("../platform");
mock.module("../platform", () => ({
	...platform,
	usePlatform: () => ({ serverUrl: "https://home.test" }),
}));
mock.module("../door/who-gets-in", () => ({ WhoGetsIn: () => null }));
mock.module("./mail-row", () => ({ MailRow: () => null }));
const { ItemsProvider } = await import("../items/items-provider");
const { FrameContext } = await import("../frame/frame-context");
const { AdminPage } = await import("./admin-page");

afterEach(cleanup);

const person = (userId: string, name: string) => ({
	userId,
	name,
	email: `${userId}@example.test`,
	waitingVaults: [],
});
const event = (id: string, name: string) => ({
	id,
	action: "sign_in",
	actor: { userId: name, name, email: null },
	entity: { id: null, type: null },
	metadataJson: null,
	result: "success",
	source: "audit_log",
	timestamp: "2026-12-01T10:00:00Z",
});

/** The page with its answers in the hand of the test. */
async function open(people: ReturnType<typeof person>[]) {
	const account = await openAccounts("mine");
	const queries: { actorUserId: string | null; result: string }[] = [];
	const answers: ((names: string[]) => void)[] = [];
	const team = { people };
	const backups = {
		enabled: true,
		failed: false,
		stale: false,
		lastBackup: new Date().toISOString(),
		externalStorage: false,
		externalDatabase: false,
		externalSecrets: false,
	};
	Object.assign(account.runtime, {
		readTeamAdmin: async () => ({ members: team.people }),
		readBackupStatus: async () => ({ ...backups }),
		readAuditLog: ({ query }: { query: (typeof queries)[number] }) => {
			queries.push(query);
			return new Promise((resolve) =>
				answers.push((names) =>
					resolve({
						events: names.map((name, at) => event(`${name}${at}`, name)),
						hasMore: true,
					}),
				),
			);
		},
	});
	const frame = { focusSearch() {}, newVault() {}, invite() {} };
	account.render(
		<ItemsProvider>
			<FrameContext.Provider value={frame}>
				<AdminPage />
			</FrameContext.Provider>
		</ItemsProvider>,
	);
	const wait = async () => {
		await account.settled();
		await Bun.sleep(5);
		await account.settled();
	};
	await account.show([], []);
	await wait();
	return {
		...account,
		team,
		backups,
		queries,
		wait,
		answer: async (...names: string[]) => {
			answers.at(-1)?.(names);
			await wait();
		},
		rows: () =>
			screen.queryAllByTestId("event-row").map((row) => row.textContent ?? ""),
	};
}

test("below a filter stand only events that it lets through", async () => {
	const { runtime, queries, answer, wait, rows } = await open([]);
	await answer("Ada");
	expect(rows()[0]).toContain("Ada");
	// More of the same leaves those that are there.
	fireEvent.click(screen.getByRole("button", { name: "Show older" }));
	await wait();
	expect(queries).toHaveLength(2);
	expect(rows()).toHaveLength(1);
	await answer("Ada", "Ben");
	expect(rows()).toHaveLength(2);

	fireEvent.click(screen.getByRole("button", { name: "Everything" }));
	await wait();
	fireEvent.click(screen.getByText("Failed"));
	await wait();
	expect(queries.at(-1)?.result).toBe("failure");
	expect(rows()).toEqual([]);
	await answer("Cleo");
	expect(rows()[0]).toContain("Cleo");
	await runtime.close();
});

test("somebody who has left the Team is no filter any more", async () => {
	const people = [person("ada", "Ada Example"), person("ben", "Ben Example")];
	const { runtime, team, queries, answer, wait, show, rows } =
		await open(people);
	await answer("Ada");
	fireEvent.click(screen.getByRole("button", { name: "Everybody" }));
	await wait();
	fireEvent.click(screen.getByRole("option", { name: "Ben Example" }));
	await wait();
	expect(queries.at(-1)?.actorUserId).toBe("ben");
	expect(rows()).toEqual([]);
	team.people = people.slice(0, 1);
	// Another set of Vaults asks for the Team again.
	await show([{ ...vault("Home") }], []);
	await wait();
	screen.getByRole("button", { name: "Everybody" });
	expect(rows()[0]).toContain("Ada");
	await runtime.close();
});

test("the administrator sees the last verified backup, stale checks and external coverage", async () => {
	const { backups, wait } = await open([]);
	await screen.findByText(/Last backup today/);
	const refresh = async () => {
		fireEvent.click(screen.getByRole("button", { name: "Check again" }));
		await wait();
	};
	backups.stale = true;
	await refresh();
	await screen.findByText(/No successful check/);
	backups.failed = true;
	backups.externalStorage = true;
	await refresh();
	await screen.findByText(/Backup failed or unavailable/);
	expect(
		screen.getByText(/Back up attachments and pictures in S3/),
	).toBeTruthy();
	backups.externalDatabase = true;
	await refresh();
	await screen.findByText(/Save your external database/);
	expect(screen.queryByText(/Last backup today/)).toBeNull();
});
