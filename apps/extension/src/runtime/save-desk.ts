/**
 * Asks once whether to save what somebody typed into a website. What they typed is only in the memory
 * of this document, for one tab and a few minutes, and the website never hears what became of it.
 */

import type { RuntimeClient } from "@bittery/client-runtime/client";
import type { Website } from "./passkey-desk";
import type {
	LoginToChange,
	PlaceToSave,
	SaveAnswer,
	SaveContent,
	SentLogin,
} from "./save-messages";
import { ready } from "./store";

type Port = Pick<
	chrome.runtime.Port,
	"disconnect" | "onMessage" | "onDisconnect"
>;
type Client = Pick<
	RuntimeClient,
	| "session"
	| "items"
	| "findWhatToSave"
	| "suggestItemValues"
	| "createItem"
	| "setLoginPassword"
>;

const FORGET_AFTER_MS = 5 * 60_000;
/** After this long with a field for the password the website has probably refused it. */
const REFUSED_AFTER_MS = 20_000;
const LOOK_EVERY_MS = 700;
/** Far more than anybody types, and little enough for a hostile page. */
const MOST_CHARACTERS = 1_000;

/** What the tab shows now. `null` when it is gone. */
export type LookAtTab = (
	tabId: number,
) => Promise<{ address: string; hasPasswordField: boolean } | null>;

export interface Question {
	content: SaveContent;
	/** Throws when it could not be saved. Then the person can try again. */
	answer(answer: SaveAnswer): Promise<void>;
	/** It is about something else now, or about nothing. */
	isOver: AbortSignal;
}

export interface SaveDesk {
	serveWebsite(port: Port, website: Website): void;
	/** What to ask in this tab. */
	questionFor(tabId: number): Question | undefined;
}

export function createSaveDesk(
	client: Client,
	{
		look,
		show,
		activeAccount,
	}: {
		look: LookAtTab;
		/** Only says that there is a question. */
		show: (tabId: number) => Promise<unknown>;
		activeAccount: () => string | null;
	},
	{
		lookEveryMs = LOOK_EVERY_MS,
		refusedAfterMs = REFUSED_AFTER_MS,
		forgetAfterMs = FORGET_AFTER_MS,
	} = {},
): SaveDesk {
	interface Typed extends SentLogin {
		origin: string;
		since: number;
		timer?: ReturnType<typeof setTimeout>;
		question?: Question;
		over?: AbortController;
	}
	const typedIn = new Map<number, Typed>();

	const forget = (tabId: number) => {
		const typed = typedIn.get(tabId);
		clearTimeout(typed?.timer);
		typedIn.delete(tabId);
		typed?.over?.abort();
	};
	client.session().subscribe(() => {
		const { state, accounts } = client.session().getSnapshot();
		if (state !== "loading" && accounts.length === 0)
			for (const tabId of [...typedIn.keys()]) forget(tabId);
	});

	const watch = (tabId: number, typed: Typed) => {
		typed.timer = setTimeout(async () => {
			const isGone = await step(tabId, typed).catch(() => true);
			if (typedIn.get(tabId) !== typed) return;
			if (isGone) forget(tabId);
			else watch(tabId, typed);
		}, lookEveryMs);
	};

	/** Whether there is nothing to wait for any more. */
	const step = async (tabId: number, typed: Typed): Promise<boolean> => {
		const age = Date.now() - typed.since;
		if (age > forgetAfterMs) return true;
		// Only the name so far. The password comes on the next page.
		if (typed.password === "") return false;
		const tab = await look(tabId);
		if (tab === null) return true;
		if (tab.hasPasswordField && typed.question === undefined)
			return age > refusedAfterMs;
		const content = await ask(client, typed, tab.address, activeAccount());
		if (typedIn.get(tabId) !== typed) return false;
		if (content === null) return true;
		if (content === "later") return false;
		const isSame =
			JSON.stringify(content.content) ===
			JSON.stringify(typed.question?.content);
		if (!isSame) {
			typed.over?.abort();
			const over = new AbortController();
			typed.over = over;
			typed.question = {
				content: content.content,
				isOver: over.signal,
				answer: async (answer) => {
					if (answer.type !== "notNow") await content.act(answer);
					if (typedIn.get(tabId) === typed) forget(tabId);
				},
			};
		}
		await show(tabId);
		return false;
	};

	return {
		serveWebsite(port, { origin, tabId }) {
			port.onMessage.addListener((message: SentLogin) => {
				port.disconnect();
				const { userName, password } = Object(message);
				const isText = (it: unknown): it is string =>
					typeof it === "string" && it.length <= MOST_CHARACTERS;
				if (!isText(userName) || !isText(password)) return;
				if (userName === "" && password === "") return;
				const { state, accounts } = client.session().getSnapshot();
				if (state !== "loading" && accounts.length === 0) return;
				const before = typedIn.get(tabId);
				const isNext =
					before?.origin === origin &&
					before.password === "" &&
					userName === "";
				forget(tabId);
				const typed: Typed = {
					origin,
					userName: isNext ? before.userName : userName.trim(),
					password,
					since: Date.now(),
				};
				typedIn.set(tabId, typed);
				watch(tabId, typed);
			});
		},
		questionFor: (tabId) => typedIn.get(tabId)?.question,
	};
}

async function ask(
	client: Client,
	{ origin, userName, password }: { origin: string } & SentLogin,
	page: string,
	accountId: string | null,
): Promise<
	| {
			content: SaveContent;
			act(answer: SaveAnswer): Promise<unknown>;
	  }
	/** Another website is open, perhaps only on the way. */
	| "later"
	| null
> {
	const typed = { address: origin, userName, password };
	const answer = await client.findWhatToSave({ typed, page, accountId });
	const { hostname: host } = new URL(origin);
	switch (answer.type) {
		case "nothing":
			return null;
		case "elsewhere":
			return "later";
		case "locked":
			return {
				content: { type: "saveLocked", host, userName },
				act: async () => {},
			};
		case "changed": {
			const logins = answer.logins.map(
				(it): LoginToChange => ({
					title: it.title,
					userName: it.userName,
					vaultName: it.vaultName,
					otherPeople: it.otherPeople,
				}),
			);
			return {
				content: { type: "change", host, logins },
				act: async (chosen) => {
					const login =
						chosen.type === "change" ? answer.logins[chosen.login] : undefined;
					if (login === undefined) throw new Error("Nothing was chosen.");
					const { accountId, itemId } = login;
					await client.setLoginPassword({ accountId, itemId, password });
				},
			};
		}
		case "new": {
			const places = await placesIn(client, answer.accountId);
			const suggested = places.findIndex(
				({ vaultId }) => vaultId === answer.vaultId,
			);
			if (suggested === -1) return null;
			return {
				content: { type: "save", host, userName, places, suggested },
				act: async (chosen) => {
					const place =
						chosen.type === "save" ? places[chosen.place] : undefined;
					if (chosen.type !== "save" || place === undefined)
						throw new Error("Nothing was chosen.");
					const { accountId, vaultId } = place;
					const { title } = await client.suggestItemValues({
						accountId,
						vaultId,
						written: { line: "website", text: host },
					});
					await client.createItem({
						accountId,
						vaultId,
						draft: {
							category: "login",
							data: {
								title: title || host,
								url: origin,
								username: userName,
								password,
								customFields: [],
								tags: [],
							},
						},
					});
				},
			};
		}
	}
}

async function placesIn(
	client: Client,
	accountId: string,
): Promise<PlaceToSave[]> {
	const items = await ready(client.items(accountId), (it) =>
		it.state === "ready" ? it.value : it.state === "failed" ? null : undefined,
	);
	return (items?.vaults ?? [])
		.filter((it) => it.role !== "read-only" && !it.unconfirmedKeyId)
		.map(({ vaultId, name, members }) => ({
			accountId,
			vaultId,
			name,
			people: Math.max(members.length, 1),
		}));
}
