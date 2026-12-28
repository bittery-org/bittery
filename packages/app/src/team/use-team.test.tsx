import { afterEach, expect, test } from "bun:test";
import { useState } from "react";
import {
	cleanup,
	fireEvent,
	openAccounts,
	screen,
	vault,
} from "../testing/open-account";

const { ItemsProvider } = await import("../items/items-provider");
const { useTeam, useTeamPeople } = await import("./use-team");
const { OwnWait } = await import("./own-wait");
const { TeamPage } = await import("./team-page");
const { InviteDialog } = await import("./invite-dialog");
const { FrameContext } = await import("../frame/frame-context");
const { LeavingProvider } = await import("../frame/leaving");

afterEach(cleanup);

const person = (userId: string, email: string) => ({
	userId,
	name: userId,
	email,
	role: "member",
	joinedAt: "2026-01-01T00:00:00Z",
	waitingVaults: [],
});

function Others() {
	useTeam();
	return <output>{useTeamPeople().map(({ name }) => name)}</output>;
}

async function open(children: React.ReactNode) {
	const account = await openAccounts("mine");
	let asked = 0;
	Object.assign(account.runtime, {
		readTeamPage: async () => {
			asked += 1;
			return {
				team: { id: "team", name: "Team", userRole: "member" },
				user: { id: "ada" },
				// Somebody has changed their address, and this Device does not know it yet.
				members: [person("ada", "new@example.test"), person("ben", "b@b.test")],
				invitations: [],
				lockedAccounts: [],
			};
		},
	});
	const wait = async () => {
		await account.settled();
		await Bun.sleep(5);
		await account.settled();
	};
	await account.show([vault("Home")], []);
	account.render(
		<ItemsProvider>
			<LeavingProvider>
				<FrameContext.Provider
					value={{ focusSearch() {}, newVault() {}, invite() {} }}
				>
					{children}
				</FrameContext.Provider>
			</LeavingProvider>
		</ItemsProvider>,
	);
	await wait();
	return { ...account, wait, asked: () => asked };
}

function Pages() {
	const [page, setPage] = useState("");
	return (
		<>
			<Others />
			{["hint", "team"].map((name) => (
				<button key={name} type="button" onClick={() => setPage(name)}>
					{name}
				</button>
			))}
			{page === "hint" && <OwnWait />}
			{page === "team" && <TeamPage />}
		</>
	);
}

test("a hint takes the Team that is here, and only the page of the Team asks again", async () => {
	const { runtime, wait, asked } = await open(<Pages />);
	expect(asked()).toBe(1);
	fireEvent.click(screen.getByText("hint"));
	await wait();
	expect(asked()).toBe(1);
	fireEvent.click(screen.getByText("team"));
	await wait();
	expect(asked()).toBe(2);
	await runtime.close();
});

test("a person knows themselves by who they are, not by their address", async () => {
	const { runtime } = await open(<Others />);
	expect(screen.getByRole("status").textContent).toBe("ben");
	await runtime.close();
});

test("the browser requirement is visible before creating an invitation", async () => {
	const account = await open(<InviteDialog isOpen onChange={() => {}} />);
	const dialog = screen.getByRole("dialog");
	expect(dialog.textContent).toContain("HTTPS without a certificate warning");
	expect(dialog.textContent).toContain("Public share links");
	expect(account.sent("createTeamInvitation")).toHaveLength(0);
	fireEvent.change(screen.getByRole("textbox"), {
		target: { value: "lee@example.test" },
	});
	fireEvent.click(screen.getByRole("button", { name: "Create invitation" }));
	await account.wait();
	expect(account.sent("createTeamInvitation")).toHaveLength(1);
	await account.runtime.close();
});
