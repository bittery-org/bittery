import { afterEach, expect, mock, test } from "bun:test";
import { cleanup, fireEvent, render, waitFor } from "@testing-library/react";

globalThis.Event = window.Event;
globalThis.CustomEvent = window.CustomEvent;

let answer: (userId: string, vaultId: string) => string | null = () => null;
const said: string[] = [];
const say = (kind: string) => (text: string, more?: { description?: string }) =>
	said.push([kind, text, more?.description].filter(Boolean).join(": "));
const ui = await import("@bittery/ui");
mock.module("@bittery/ui", () => ({
	...ui,
	toast: Object.assign(say("ok"), { error: say("not") }),
}));
mock.module("../team/use-team", () => ({ TEAM_KEYS: [] }));
const { toast } = await import("@bittery/ui");
mock.module("../frame/messages", () => ({ useToast: () => toast }));
mock.module("@bittery/client-runtime/react", () => ({
	useRuntimeGiveAccess: () => ({
		mutateAsync: async (input: {
			userIds: string[];
			vaults: { vaultId: string }[];
		}) =>
			input.vaults.flatMap(({ vaultId }) =>
				input.userIds.map((userId) => ({
					userId,
					vaultId,
					refused: answer(userId, vaultId),
				})),
			),
	}),
}));
const { m } = await import("@bittery/i18n/paraglide/messages");
mock.module("@bittery/i18n/react", () => ({ useI18n: () => ({ m }) }));

const { GiveAccessProvider, useGiveAccess } = await import("./give-access");

const jonas = { userId: "jonas", name: "Jonas Brandt" };
const mila = { userId: "mila", name: "Mila Brandt" };
const vault = (name: string) => ({
	vaultId: name.toLowerCase(),
	name,
	role: "member" as const,
});

async function give(people: (typeof jonas)[], vaults: string[]) {
	function Asks() {
		const { give } = useGiveAccess();
		return (
			<button
				type="button"
				onClick={() => void give({ people, vaults: vaults.map(vault) })}
			>
				give
			</button>
		);
	}
	const page = render(
		<GiveAccessProvider>
			<Asks />
		</GiveAccessProvider>,
	);
	fireEvent.click(page.getByText("give"));
	await waitFor(() => expect(said.length).toBeGreaterThan(0));
}

afterEach(() => {
	cleanup();
	said.length = 0;
	answer = () => null;
});

test("it says who sees which Vault now", async () => {
	await give([jonas], ["Family", "House"]);
	expect(said).toEqual([
		`ok: ${m.access_given_one({ people: "Jonas", vaults: "Family and House" })}`,
	]);
});

test("a refused Vault is named with the reason, and the others count", async () => {
	answer = (_, vaultId) =>
		vaultId === "house" ? "RECIPIENT_KEY_CHANGED" : null;
	await give([jonas], ["Family", "House", "School"]);
	expect(said).toEqual([
		`ok: ${m.access_given_one({ people: "Jonas", vaults: "Family and School" })}`,
		`not: ${m.access_refused_one({ people: "Jonas", vaults: "House" })}: ${m.error_recipient_key_changed()}`,
	]);
});

test("several people get a Vault at once", async () => {
	await give([jonas, mila], ["Family"]);
	expect(said).toEqual([
		`ok: ${m.access_given({ people: "Jonas and Mila", vaults: "Family" })}`,
	]);
});
