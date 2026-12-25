/**
 * The list at a field. A content script says that somebody went into one, and a page of the Extension
 * in a frame shows what fits. The website learns that there is a list, and not what is in it.
 *
 * A website can put a frame with this page anywhere. It shows nothing without the id, which only the
 * content script gets and which counts for one tab and one list.
 */

import type {
	BiometricHardware,
	RuntimeClient,
} from "@bittery/client-runtime/client";
import type { AppLink } from "./app-link";
import type { FillDesk } from "./fill-desk";
import type { FillKind, FillWish } from "./fill-messages";
import type {
	FromListFrame,
	FromListPage,
	ListContent,
	ListRow,
	PointContent,
	PointStep,
	ToListPage,
} from "./list-messages";
import type { Website } from "./passkey-desk";
import type { Question } from "./save-desk";
import type { SaveContent, SaveOutcome } from "./save-messages";
import { ready } from "./store";

type Port = Pick<
	chrome.runtime.Port,
	"postMessage" | "disconnect" | "onMessage" | "onDisconnect"
>;
type Client = Pick<RuntimeClient, "session" | "items" | "findLogins">;

const MOST_ROWS = 20;
/** How long "Saved" stands there. */
const SAID_FOR_MS = 2_500;
const KINDS: readonly FillKind[] = ["login", "card", "person"];

interface Choice {
	accountId: string;
	itemId: string;
}

interface Found {
	content: ListContent | SaveContent | PointContent;
	choices: Choice[];
	/** Set while somebody shows the fields. */
	pointing?: ReturnType<FillDesk["pointing"]>;
	/** Set for the question whether to save something. */
	question?: Question;
}

export interface ListDesk {
	serveWebsite(port: Port, website: Website): void;
	serveFrame(port: Port, tabId: number): void;
}

export function createListDesk(
	client: Client,
	{
		allow,
		pointing,
		openWindow,
		questionFor,
		app,
	}: {
		/** Lets the page ask for the values of this one Item. */
		allow: (wish: FillWish) => void;
		pointing: FillDesk["pointing"];
		openWindow: (tabId: number) => Promise<boolean>;
		questionFor: (tabId: number) => Question | undefined;
		app: Pick<
			AppLink,
			"unlock" | "noteUse" | "look" | "biometrics" | "settled"
		>;
	},
): ListDesk {
	interface Open extends Found {
		id: string;
		kind?: FillKind;
		website: Website;
		page: Port;
		frame?: Port;
		isAnswered?: boolean;
	}
	/** By their ids. */
	const lists = new Map<string, Open>();
	/** Each tab has one list and one question. A new one takes the place of the one before. */
	const sameAs = ({ website, question }: Open) =>
		[...lists.values()].find(
			(it) =>
				it.website.tabId === website.tabId &&
				(it.question === undefined) === (question === undefined),
		);

	const close = (list: Open, isFieldNext = false) => {
		if (!lists.delete(list.id)) return;
		list.pointing?.cancel();
		list.page.postMessage({ type: "close", isFieldNext } satisfies ToListPage);
		list.frame?.disconnect();
	};

	const act = async (list: Open, message: FromListFrame) => {
		const { origin, tabId } = list.website;
		switch (message.type) {
			case "height":
				return list.page.postMessage({
					type: "height",
					height: Number(message.height) || 0,
				} satisfies ToListPage);
			case "choose": {
				const choice = list.choices[message.row];
				if (choice === undefined) return;
				app.noteUse();
				if (isLocked()) await app.settled();
				if (!lists.has(list.id)) return;
				allow({ ...choice, tabId, origin, isForeign: false });
				list.page.postMessage({ type: "fill" } satisfies ToListPage);
				return close(list);
			}
			case "openWindow":
				// The question comes back by itself once Bittery is open.
				close(list);
				await openWindow(tabId);
				return;
			case "unlock": {
				if (await app.unlock()) return;
				close(list);
				await openWindow(tabId);
				return;
			}
			case "answer": {
				const { question } = list;
				if (question === undefined || list.isAnswered) return;
				list.isAnswered = true;
				const say = (outcome: SaveOutcome) => list.frame?.postMessage(outcome);
				try {
					await question.answer(message.answer);
				} catch {
					list.isAnswered = false;
					return say({ type: "failed" });
				}
				if (message.answer.type === "notNow") return close(list);
				say({ type: "saved" });
				setTimeout(() => close(list), SAID_FOR_MS);
				return;
			}
			case "close":
				return close(list, true);
		}
	};

	const isLocked = () => {
		const { state, accounts } = client.session().getSnapshot();
		return (
			state !== "loading" &&
			!accounts.some(({ access }) => access === "unlocked")
		);
	};
	/** A list that was locked shows what is in it as soon as it is open. */
	client.session().subscribe(() => {
		const { accounts } = client.session().getSnapshot();
		if (!accounts.some(({ access }) => access === "unlocked")) return;
		for (const list of lists.values()) {
			if (list.content.type !== "locked" || list.kind === undefined) continue;
			const { kind, website } = list;
			list.kind = undefined;
			void find(client, kind, website.origin, null).then(
				(found) => {
					if (found === null) return close(list, true);
					Object.assign(list, found);
					list.frame?.postMessage(found.content);
				},
				() => close(list, true),
			);
		}
	});

	return {
		serveWebsite(port, website) {
			const { tabId, origin } = website;
			let mine: Open | undefined;
			let isGone = false;
			port.onDisconnect.addListener(() => {
				isGone = true;
				if (!mine || !lists.delete(mine.id)) return;
				mine.pointing?.cancel();
				mine.frame?.disconnect();
			});
			port.onMessage.addListener(async (message: FromListPage) => {
				if (mine !== undefined) {
					if (mine.content.type !== "point") return;
					const step = stepFrom(message);
					mine.content = { ...mine.content, step };
					mine.frame?.postMessage(mine.content);
					const { id } = mine;
					if (step === "done")
						setTimeout(() => {
							const list = lists.get(id);
							if (list) close(list);
						}, SAID_FOR_MS);
					return;
				}
				app.look();
				if (isLocked()) await app.settled();
				const asked = Object(message).kind;
				const kind = KINDS.find((it) => it === asked);
				const question = questionFor(tabId);
				const shows = asked === "point" ? pointing(website) : undefined;
				const found: Found | null = shows
					? {
							content: {
								type: "point",
								step: stepFrom(message),
								host: new URL(origin).host,
							},
							choices: [],
							pointing: shows,
						}
					: asked === "question" && question
						? { content: question.content, choices: [], question }
						: kind
							? await find(client, kind, origin, app.biometrics()).catch(
									() => null,
								)
							: null;
				if (isGone) return;
				if (found === null) return port.disconnect();
				const list: Open = {
					...found,
					kind,
					id: crypto.randomUUID(),
					website,
					page: port,
				};
				const before = sameAs(list);
				if (before) close(before);
				mine = list;
				lists.set(list.id, list);
				list.question?.isOver.addEventListener("abort", () => {
					if (!list.isAnswered) close(list);
				});
				port.postMessage({ type: "show", id: mine.id } satisfies ToListPage);
			});
		},
		serveFrame(port, tabId) {
			let mine: Open | undefined;
			port.onMessage.addListener((message: FromListFrame) => {
				if (mine) return void act(mine, message);
				const list =
					message.type === "hello" ? lists.get(message.id) : undefined;
				if (
					list === undefined ||
					list.frame !== undefined ||
					list.website.tabId !== tabId
				)
					return port.disconnect();
				mine = list;
				mine.frame = port;
				port.postMessage(mine.content);
			});
			port.onDisconnect.addListener(() => {
				if (mine) close(mine);
			});
		},
	};
}

const stepFrom = (message: unknown): PointStep => {
	const { step } = Object(message);
	return step === "password" || step === "done" ? step : "userName";
};

/** `null` when there is nothing to say at this field. */
async function find(
	client: Client,
	kind: FillKind,
	origin: string,
	biometrics: BiometricHardware | null,
): Promise<Found | null> {
	const accounts = await ready(client.session(), (it) =>
		it.state === "loading" ? undefined : it.accounts,
	);
	const open = accounts.filter(({ access }) => access === "unlocked");
	if (open.length === 0)
		return accounts.some(({ access }) => access === "locked")
			? { content: { type: "locked", biometrics }, choices: [] }
			: null;
	const shown = new Map(
		await Promise.all(
			open.map(
				async ({ accountId }) =>
					[
						accountId,
						await ready(client.items(accountId), (it) =>
							it.state === "ready"
								? it.value
								: it.state === "failed"
									? null
									: undefined,
						),
					] as const,
			),
		),
	);
	const vaultOf = (accountId: string, vaultId: string) => {
		const vaults = shown.get(accountId)?.vaults ?? [];
		return vaults.find((vault) => vault.vaultId === vaultId);
	};
	const rowOf = (
		accountId: string,
		vaultId: string,
		title: string,
		note: string,
		losesEncryption = false,
	): ListRow => {
		const vault = vaultOf(accountId, vaultId);
		return {
			title,
			note: [note, vault?.name].filter(Boolean).join(" · "),
			vault: {
				color: vault?.color ?? "neutral",
				icon: vault?.icon ?? null,
				imageUrl: vault?.imageUrl ?? null,
			},
			losesEncryption,
		};
	};

	if (kind === "login") {
		const { logins, similar } = await client.findLogins(origin);
		if (logins.length === 0)
			return similar
				? {
						content: { type: "similar", isSuspicious: similar.isSuspicious },
						choices: [],
					}
				: null;
		const first = logins.slice(0, MOST_ROWS);
		const hasTwins = new Set(first.map(({ title }) => title)).size > 1;
		return {
			choices: first.map(({ accountId, itemId }) => ({ accountId, itemId })),
			content: {
				type: "rows",
				kind,
				rows: first.map((it) =>
					rowOf(
						it.accountId,
						it.vaultId,
						it.userName || it.title,
						hasTwins && it.userName ? it.title : "",
						it.losesEncryption,
					),
				),
			},
		};
	}
	// Core refuses them there, whoever chooses.
	if (!hasEncryption(origin)) return null;
	const category = kind === "card" ? "credit-card" : "identity";
	const rows = [...shown].flatMap(([accountId, items]) =>
		(items?.items ?? [])
			.filter((it) => !it.deletedAt && !it.unsaved)
			.flatMap(({ itemId, vaultId, data }) => {
				if (data.category !== category) return [];
				const { title } = data.data;
				const note =
					data.category === "credit-card"
						? `•••• ${data.data.cardNumber?.slice(-4) ?? ""}`
						: data.category === "identity"
							? (data.data.addresses?.[0]?.street ?? "")
							: "";
				const usedAt = items?.lastUsed.items[itemId] ?? "";
				return [
					{
						usedAt,
						choice: { accountId, itemId },
						row: rowOf(accountId, vaultId, title, note),
					},
				];
			}),
	);
	if (rows.length === 0) return null;
	const first = rows
		.sort((a, b) => b.usedAt.localeCompare(a.usedAt))
		.slice(0, MOST_ROWS);
	return {
		choices: first.map(({ choice }) => choice),
		content: { type: "rows", kind, rows: first.map(({ row }) => row) },
	};
}

export function hasEncryption(origin: string): boolean {
	const { protocol, hostname } = new URL(origin);
	return (
		protocol === "https:" ||
		hostname === "localhost" ||
		hostname.endsWith(".localhost")
	);
}
