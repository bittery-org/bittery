/**
 * Asks once whether to save what somebody typed into a website. What they typed is only in the memory
 * of this document, for one tab and a few minutes, and the website never hears what became of it.
 */

import type { RuntimeClient } from "@bittery/client-runtime/client";
import type { Website } from "./page";
import type {
	LoginToChange,
	PlaceToSave,
	SaveAnswer,
	SaveContent,
	SentLogin,
	VaultFace,
} from "./save-messages";
import { faceOf, ready } from "./store";
import { whoseOf } from "./whose";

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
	| "trashItem"
	| "moveItem"
	| "setQuietWebsite"
>;

const FORGET_AFTER_MS = 5 * 60_000;
/** After this long with a field for the password the website has probably refused it. */
const REFUSED_AFTER_MS = 20_000;
const LOOK_EVERY_MS = 700;
/** Longer than Core ever looks, so that the page cannot tell from the time what is saved. */
const SAID_AFTER_MS = 250;
/** How long somebody can take back what was saved. */
export const UNDO_FOR_MS = 8_000;
/** Far more than anybody types, and little enough for a hostile page. */
const MOST_CHARACTERS = 1_000;

/** What the tab shows now. `null` when it is gone. */
export type LookAtTab = (tabId: number) => Promise<{
	address: string;
	documentId?: string;
	hasPasswordField: boolean;
} | null>;

export interface Question {
	content: SaveContent;
	/** What there is to say then, if anything. Throws when it failed, and the person can try again. */
	answer(answer: SaveAnswer): Promise<SaveContent | null>;
	/** It is about something else now, or about nothing. */
	isOver: AbortSignal;
}

/** What the frame shows, and what an answer to it does. */
export interface Card {
	content: SaveContent;
	act(answer: SaveAnswer): Promise<Card | null>;
	/** Saves it without a question, if nobody has to say anything about it. */
	byItself?(): Promise<Card | null>;
}

export interface SaveDesk {
	serveWebsite(port: Port, website: Website): void;
	/** What to ask in this tab. */
	questionFor(
		tabId: number,
		origin?: string,
		documentId?: string,
	): Question | undefined;
	/** Says in this tab what was saved, with the way back. */
	tell(tabId: number, card: Card): void;
}

export function createSaveDesk(
	client: Client,
	{
		look,
		wasGenerated,
		show,
		activeAccount,
	}: {
		look: LookAtTab;
		wasGenerated: (
			id: string,
			password: string,
			origin: string,
		) => Promise<boolean>;
		/** Only says that there is a question. */
		show: (tabId: number) => Promise<unknown>;
		activeAccount: () => string | null;
	},
	{
		lookEveryMs = LOOK_EVERY_MS,
		refusedAfterMs = REFUSED_AFTER_MS,
		forgetAfterMs = FORGET_AFTER_MS,
		undoForMs = UNDO_FOR_MS,
		saidAfterMs = SAID_AFTER_MS,
	} = {},
): SaveDesk {
	interface Typed extends SentLogin {
		origin: string;
		since: number;
		timer?: ReturnType<typeof setTimeout>;
		question?: Question;
		shown?: Website;
		over?: AbortController;
		/** It was saved without a question. */
		savedAt?: number;
		faces: Faces;
	}
	const typedIn = new Map<number, Typed>();
	/** Who signed in there last. */
	const names = new Map<
		number,
		{ origin: string; userName: string; until: number }
	>();

	/**
	 * The open Accounts, and whether their Vaults have come. After a sign-in, an unlock or a start of the browser
	 * they are still on the way, and Core would say that there is nothing to save.
	 */
	const hasCome = new Map<string, boolean>();
	const isAllHere = (): boolean => {
		const { state, accounts } = client.session().getSnapshot();
		if (state === "loading") return false;
		const open = accounts.filter(({ access }) => access === "unlocked");
		for (const { accountId } of open) {
			if (hasCome.has(accountId)) continue;
			hasCome.set(accountId, false);
			void itemsOf(client, accountId).then(
				() => hasCome.has(accountId) && hasCome.set(accountId, true),
			);
		}
		return open.every(({ accountId }) => hasCome.get(accountId));
	};

	const forget = (tabId: number) => {
		const typed = typedIn.get(tabId);
		clearTimeout(typed?.timer);
		typedIn.delete(tabId);
		typed?.over?.abort();
	};
	client.session().subscribe(() => {
		const { state, accounts } = client.session().getSnapshot();
		if (state === "loading") return;
		for (const { accountId, access } of accounts)
			if (access !== "unlocked") hasCome.delete(accountId);
		if (accounts.length > 0) return;
		hasCome.clear();
		for (const tabId of [...typedIn.keys()]) forget(tabId);
		names.clear();
	});

	const watch = (tabId: number, typed: Typed) => {
		typed.timer = setTimeout(async () => {
			// What fails may work the next time, and after some time it is forgotten anyway.
			const isGone = await step(tabId, typed).catch(() => false);
			if (typedIn.get(tabId) !== typed) return;
			if (isGone) forget(tabId);
			else watch(tabId, typed);
		}, lookEveryMs);
	};

	/** Whether there is nothing to wait for any more. */
	const step = async (tabId: number, typed: Typed): Promise<boolean> => {
		const age = Date.now() - typed.since;
		if (age > forgetAfterMs) return true;
		if (typed.savedAt !== undefined) {
			// The website may still go on from page to page.
			await show(tabId);
			return Date.now() - typed.savedAt > undoForMs;
		}
		// Only the name so far. The password comes on the next page.
		if (typed.password === "") return false;
		const tab = await look(tabId);
		if (tab === null) return true;
		if (
			typed.shown &&
			(tab.documentId !== typed.shown.documentId ||
				tab.address !== typed.shown.url)
		)
			return true;
		if (tab.hasPasswordField && typed.question === undefined)
			return age > refusedAfterMs;
		if (!isAllHere()) return false;
		const inTime = new Promise((resolve) => setTimeout(resolve, saidAfterMs));
		const website = tab.documentId
			? {
					tabId,
					documentId: tab.documentId,
					url: tab.address,
					origin: new URL(tab.address).origin,
				}
			: undefined;
		const card = await ask(
			website ? onPage(client, website) : client,
			typed,
			tab.address,
			activeAccount(),
			wasGenerated,
		);
		if (typedIn.get(tabId) !== typed) return false;
		if (card === null) return true;
		if (card === "later") return false;
		const isSame =
			JSON.stringify(card.content) === JSON.stringify(typed.question?.content);
		if (!isSame) {
			typed.shown = website;
			const saved = (await card.byItself?.().catch(() => null)) ?? null;
			if (saved) typed.savedAt = Date.now();
			if (typedIn.get(tabId) !== typed) return false;
			putQuestion(tabId, typed, saved ?? card);
		}
		await inTime;
		if (typedIn.get(tabId) === typed) await show(tabId);
		return false;
	};
	const putQuestion = (tabId: number, typed: Typed, first: Card) => {
		typed.over?.abort();
		const over = new AbortController();
		let card = first;
		typed.over = over;
		typed.question = {
			content: first.content,
			isOver: over.signal,
			answer: async (answer) => {
				if (typed.origin && answer.type !== "notNow") {
					const tab = await look(tabId);
					if (
						!tab ||
						new URL(tab.address).origin !==
							(typed.shown?.origin ?? typed.origin) ||
						(typed.shown &&
							(tab.documentId !== typed.shown.documentId ||
								tab.address !== typed.shown.url))
					)
						throw nothingChosen();
				}
				const next = answer.type === "notNow" ? null : await card.act(answer);
				if (next) card = next;
				if (typedIn.get(tabId) === typed) forget(tabId);
				return next?.content ?? null;
			},
		};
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
				forget(tabId);
				// The page for the password does not say whose it is, however often it is sent.
				const before = names.get(tabId);
				const isKnown = before?.origin === origin && Date.now() < before.until;
				const name = userName.trim() || (isKnown ? before.userName : "");
				if (name) {
					const until = Date.now() + forgetAfterMs;
					names.set(tabId, { origin, userName: name, until });
				} else names.delete(tabId);
				const typed: Typed = {
					origin,
					userName: name,
					password,
					since: Date.now(),
					faces: new Map(),
				};
				typedIn.set(tabId, typed);
				// They come while the page goes on, so usually nobody waits for them.
				isAllHere();
				watch(tabId, typed);
			});
		},
		questionFor: (tabId, origin, documentId) => {
			const typed = typedIn.get(tabId);
			if (typed?.shown && typed.shown.documentId !== documentId) return;
			return origin &&
				typed?.origin &&
				origin !== (typed.shown?.origin ?? typed.origin)
				? undefined
				: typed?.question;
		},
		tell(tabId, card) {
			forget(tabId);
			const now = Date.now();
			const said = { origin: "", userName: "", password: "" };
			const faces: Faces = new Map();
			const typed: Typed = { ...said, since: now, savedAt: now, faces };
			typedIn.set(tabId, typed);
			putQuestion(tabId, typed, card);
			watch(tabId, typed);
		},
	};
}

/** The signs of the Vaults in the question. Nobody has to read all Items again with every look at the page. */
type Faces = Map<string, VaultFace>;

/** Scope the original offer and its follow-up actions to the document that displayed it.
 * The offscreen adapter takes this context off before sending a named action to Desktop. */
function onPage(client: Client, website: Website): Client {
	const bound = <T>(input: T) => ({ ...input, website });
	return {
		...client,
		createItem: (input) => client.createItem(bound(input)),
		setLoginPassword: (input) => client.setLoginPassword(bound(input)),
		trashItem: (input) => client.trashItem(bound(input)),
		moveItem: (input) => client.moveItem(bound(input)),
		setQuietWebsite: (input) => client.setQuietWebsite(bound(input)),
	};
}

const nothingChosen = () => new Error("Nothing was chosen.");

async function ask(
	client: Client,
	{
		origin,
		userName,
		password,
		faces,
	}: { origin: string; faces: Faces } & SentLogin,
	page: string,
	accountId: string | null,
	wasGenerated: (
		id: string,
		password: string,
		origin: string,
	) => Promise<boolean>,
): Promise<
	| Card
	/** Another website is open, perhaps only on the way, or a Vault is not here yet. */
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
				act: async () => null,
			};
		case "changed": {
			const whose = whoseOf(
				client.session().getSnapshot().accounts,
				answer.logins,
				({ title, userName, vaultName }) =>
					JSON.stringify([title, userName, vaultName]),
			);
			for (const { accountId, vaultId } of answer.logins) {
				if (faces.has(vaultId)) continue;
				const vaults = (await itemsOf(client, accountId))?.vaults ?? [];
				for (const vault of vaults) faces.set(vault.vaultId, faceOf(vault));
			}
			const logins = answer.logins.map(
				(it, at): LoginToChange => ({
					account: whose[at] ?? null,
					title: it.title,
					userName: it.userName,
					vaultName: it.vaultName,
					vault: faces.get(it.vaultId) ?? faceOf(undefined),
					otherPeople: it.otherPeople,
				}),
			);
			return {
				content: { type: "change", host, logins },
				act: async (chosen) => {
					const login =
						chosen.type === "change" ? answer.logins[chosen.login] : undefined;
					if (login === undefined) throw nothingChosen();
					return changePassword(client, login, password);
				},
			};
		}
		case "new": {
			const places = await placesIn(client, answer.accountId);
			const suggested = places.findIndex(
				({ vaultId }) => vaultId === answer.vaultId,
			);
			const [place] = places.slice(suggested);
			// Core has a Vault that has not come here yet.
			if (suggested === -1 || place === undefined) return "later";
			const about = { host, userName, places };
			const login = { origin, userName, password };
			return {
				content: { type: "save", ...about, suggested },
				act: async (chosen) => {
					if (chosen.type === "never") {
						const { accountId } = answer;
						const quiet = { accountId, address: origin, isQuiet: true };
						await client.setQuietWebsite(quiet);
						return null;
					}
					const place =
						chosen.type === "save" ? places[chosen.place] : undefined;
					if (place === undefined) throw nothingChosen();
					return saveLogin(client, login, place);
				},
				byItself: async () => {
					// Where other people would see it, somebody has to say so.
					if (
						new URL(page).origin !== origin ||
						!place.isPersonal ||
						place.people !== 1
					)
						return null;
					const isMade = await wasGenerated(place.accountId, password, origin);
					if (!isMade) return null;
					const itemId = await create(client, login, place, true);
					return saved(place.name, "move", async () =>
						askWhere(client, about, place, itemId),
					);
				},
			};
		}
	}
}

const saved = (
	vaultName: string,
	next: "undo" | "move" | null,
	go?: () => Promise<Card | null>,
): Card => ({
	content: { type: "saved", vaultName, next },
	act: async ({ type }) => {
		if (type !== next || !go) throw nothingChosen();
		return go();
	},
});

/** The old password stays in the history, and comes back when somebody undoes it. */
export async function changePassword(
	client: Pick<Client, "items" | "setLoginPassword">,
	{
		accountId,
		itemId,
		vaultName,
		guard,
	}: {
		accountId: string;
		itemId: string;
		vaultName: string;
		guard?: import("@bittery/client-runtime/protocol").ItemEditGuard;
	},
	password: string,
): Promise<Card> {
	const before = await passwordOf(client, accountId, itemId);
	await client.setLoginPassword({
		accountId,
		itemId,
		password,
		...(guard && { guard }),
	});
	if (guard) {
		const changed = (await itemsOf(client, accountId))?.items.find(
			(it) => it.itemId === itemId,
		)?.editGuard;
		if (!changed || guard.contentId === changed.contentId)
			return saved(vaultName, null);
		return saved(vaultName, "undo", async () => {
			const undo = { accountId, itemId, guard: changed, password: "" };
			await client.setLoginPassword(undo);
			return null;
		});
	}
	if (!before) return saved(vaultName, null);
	return saved(vaultName, "undo", async () => {
		const old = { accountId, itemId, password: before };
		await client.setLoginPassword(old);
		return null;
	});
}

export async function saveLogin(
	client: Pick<Client, "suggestItemValues" | "createItem" | "trashItem">,
	login: { origin: string } & SentLogin,
	place: PlaceToSave,
): Promise<Card> {
	const itemId = await create(client, login, place);
	return saved(place.name, "undo", undoNew(client, place, itemId));
}

async function create(
	client: Pick<Client, "suggestItemValues" | "createItem">,
	{ origin, userName, password }: { origin: string } & SentLogin,
	{ accountId, vaultId }: PlaceToSave,
	automatic = false,
): Promise<string> {
	const { hostname: host } = new URL(origin);
	const { title } = await client.suggestItemValues({
		accountId,
		vaultId,
		written: { line: "website", text: host },
	});
	const { itemId } = await client.createItem({
		...(automatic && { automatic }),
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
	return itemId;
}

const undoNew =
	(
		client: Pick<Client, "trashItem">,
		{ accountId }: PlaceToSave,
		itemId: string,
	) =>
	async () => {
		await client.trashItem({ accountId, itemId });
		return null;
	};

/** It is saved already. Nobody was asked where, so they can still say it. */
const askWhere = (
	client: Client,
	about: { host: string; userName: string; places: PlaceToSave[] },
	now: PlaceToSave,
	itemId: string,
): Card => ({
	content: {
		type: "save",
		...about,
		suggested: about.places.indexOf(now),
		isSaved: true,
	},
	act: async (chosen) => {
		const place =
			chosen.type === "save" ? about.places[chosen.place] : undefined;
		if (place === undefined) throw nothingChosen();
		if (place === now)
			return saved(now.name, "undo", undoNew(client, now, itemId));
		const moveTo = ({ accountId, vaultId: targetVaultId }: PlaceToSave) =>
			client.moveItem({ accountId, itemId, targetVaultId });
		await moveTo(place);
		// Only the move goes back. The login itself was saved before.
		return saved(place.name, "undo", async () => {
			await moveTo(now);
			return saved(now.name, null);
		});
	},
});

async function passwordOf(
	client: Pick<Client, "items">,
	accountId: string,
	itemId: string,
): Promise<string | undefined> {
	const items = await itemsOf(client, accountId);
	const data = items?.items.find((it) => it.itemId === itemId)?.data;
	return data?.category === "login"
		? (data.data.password ?? undefined)
		: undefined;
}

const itemsOf = (client: Pick<Client, "items">, accountId: string) =>
	ready(client.items(accountId), (it) =>
		it.state === "ready" ? it.value : it.state === "failed" ? null : undefined,
	);

/** One's own Vaults first, then the shared ones, each by name. */
export async function placesIn(
	client: Pick<Client, "items">,
	accountId: string,
): Promise<PlaceToSave[]> {
	const items = await itemsOf(client, accountId);
	const { compare } = new Intl.Collator(undefined, { numeric: true });
	return (items?.vaults ?? [])
		.filter((it) => it.role !== "read-only" && !it.unconfirmedKeyId)
		.sort(
			(a, b) =>
				Number(a.vaultType === "team") - Number(b.vaultType === "team") ||
				compare(a.name, b.name),
		)
		.map((vault) => ({
			accountId,
			vaultId: vault.vaultId,
			name: vault.name,
			vault: faceOf(vault),
			isPersonal: vault.vaultType === "personal",
			people: Math.max(vault.members.length, 1),
		}));
}
