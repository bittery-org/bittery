import { afterEach, expect, mock, test } from "bun:test";
import type { AuditLogEvent } from "@bittery/client-runtime/protocol";
import { I18nProvider } from "@bittery/i18n/react/browser";
import { cleanup, render, screen } from "@testing-library/react";
import type { TeamPerson } from "../team/use-team";

mock.module("../frame/open-card", () => ({
	useOpenCard: () => ({ openId: null, open() {}, close() {} }),
}));
mock.module("../items/items-provider", () => ({
	useItems: () => ({
		items: [],
		trashedItems: [],
		vaultById: new Map([["club", { name: "Club" }]]),
	}),
}));
mock.module("./deed-card", () => ({ DeedCard: () => null }));
const { Events } = await import("./events");

afterEach(cleanup);

const person = (userId: string, name: string) =>
	({ userId, name, email: `${userId}@example.test` }) as TeamPerson;
const event = (id: string, who: TeamPerson, more: object = {}) =>
	({
		id,
		action: "sign_in",
		actor: { userId: who.userId, name: who.name, email: who.email },
		entity: { id: null, type: null },
		metadataJson: null,
		result: "success",
		source: "audit_log",
		timestamp: new Date().toISOString(),
		...more,
	}) as unknown as AuditLogEvent;
const rows = () =>
	screen.getAllByTestId("event-row").map((row) => row.textContent ?? "");

test("two people with the same name are two people", () => {
	const people = [
		person("alex1", "Alex Example"),
		person("alex2", "Alex Example"),
	];
	const [first, second] = people as [TeamPerson, TeamPerson];
	const events = [event("1", first), event("2", second), event("3", second)];
	render(<Events events={events} people={people} />, { wrapper: I18nProvider });
	expect(rows()).toHaveLength(2);
	expect(rows()[0]).toContain("alex1@example.test");
	expect(rows()[1]).toContain("alex2@example.test");
	expect(rows()[1]).toContain("2");
});

test("whoever was added is named so that nobody else is meant", () => {
	const people = [
		person("ada", "Ada Example"),
		person("alex1", "Alex Example"),
		person("alex2", "Alex Other"),
	];
	const [ada] = people as [TeamPerson];
	const added = (id: string, addedUserId: string) =>
		event(id, ada, {
			action: "vault_member_added",
			entity: { id: "club", type: "vault" },
			metadataJson: JSON.stringify({ addedUserId }),
		});
	render(
		<Events
			events={[added("1", "alex2"), added("2", "ada")]}
			people={people}
		/>,
		{ wrapper: I18nProvider },
	);
	expect(rows()[0]).toContain("Alex Other");
	expect(rows()[1]).toContain("Added Ada to");
	expect(rows()[1]).not.toContain("ada@example.test");
});

test("somebody who has left is named where others did something to them", () => {
	const ada = person("ada", "Ada Example");
	const gone = person("gone", "Oskar Lindner");
	const added = event("2", ada, {
		action: "vault_member_added",
		entity: { id: "club", type: "vault" },
		metadataJson: JSON.stringify({ addedUserId: "gone" }),
	});
	render(<Events events={[event("1", gone), added]} people={[ada]} />, {
		wrapper: I18nProvider,
	});
	expect(rows()[0]).toContain("Oskar Lindner");
	expect(rows()[1]).toContain("Added Oskar Lindner to");
});
