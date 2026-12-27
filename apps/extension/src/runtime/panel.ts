import type { RuntimeTransport } from "@bittery/client-runtime/client";
import type {
	BrowserAction,
	BrowserAnswer,
	BrowserRow,
	FormDraft,
	ItemEditGuard,
	ItemProjection,
	ItemsProjection,
	LoginForPage,
	ObservationRequest,
	RuntimeProjection,
	RuntimeRequest,
} from "@bittery/client-runtime/protocol";
import type { State } from "./app-link";
import type { Website } from "./page";
import { accountLabel } from "./whose";

type Rows = Extract<BrowserAnswer, { type: "rows" }>;
type Ask = (
	accountId: string,
	action: BrowserAction,
	where?: Partial<Website> & { receipt?: string },
	signal?: AbortSignal,
) => Promise<BrowserAnswer>;
export type WindowSearch = {
	hits: string[];
	counts: Record<string, number>;
};
export type WindowRequest =
	| { type: "searchWindow"; accountId: string; query: string; vaultId?: string }
	| { type: "detailsWindow"; accountId: string; guard: ItemEditGuard }
	| { type: "editWindow"; accountId: string; guard: ItemEditGuard };
const unavailable = () => new Error("This choice is no longer available.");

function itemOf(
	accountId: string,
	{ item, guard, address, username }: BrowserRow,
): ItemProjection {
	const { title, category, vaultId, itemId, favorite, steps, status, detail } =
		item;
	const data: ItemProjection["data"] =
		category === "login"
			? { category, data: { title, username, url: address } }
			: category === "credit-card"
				? {
						category,
						data: {
							title,
							cardNumber: detail?.type === "cardEnd" ? detail.value : undefined,
						},
					}
				: category === "identity"
					? { category, data: { title } }
					: category === "authenticator"
						? { category, data: { title, totpSecret: "" } }
						: { category, data: { title, note: "" } };
	const view = {
		accountId,
		itemId,
		vaultId,
		favorite,
		status,
		hasTotp: steps.includes("code"),
		editGuard: guard,
		availableSteps: steps,
		data,
		createdAt: "",
		updatedAt: "",
		changedBy: { type: "you" as const },
	};
	return view;
}

/** Only display rows for this view. The window uses the same components as Desktop. */
function viewOf(
	accountId: string,
	answer: Rows,
	revision: string,
): ItemsProjection {
	const items = answer.rows.map((row) => itemOf(accountId, row));
	// Shared UI needs the member count and whether a Vault is shared. Desktop sends no member directory.
	const vaults = answer.vaults.map(({ people, ...v }) => ({
		...v,
		keyRotationDue: false,
		members: Array.from({ length: people }, (_, i) => ({
			email: "",
			userId: "",
			name: "",
			isYou: i === 0,
			role: v.role,
		})),
	}));
	const lastUsed = {
		items: Object.fromEntries(
			answer.rows.flatMap((row) =>
				row.usedAt ? [[row.item.itemId, row.usedAt]] : [],
			),
		),
		vaults: {},
	};
	return {
		accountId,
		replicaRevision: revision,
		items,
		vaults,
		nextVaultColor: "teal",
		lastUsed,
	};
}

/** This adapter is local to the Extension. It only ever sends named browser actions to Desktop. */
export function createPanel(
	state: State,
	ask: Ask,
	preferences?: Pick<Storage, "getItem" | "setItem">,
) {
	const iconsKey = (id: string) => `bittery-site-icons:${id}`;
	const ids = state.accounts.map((a) => a.accountId);
	const observers = new Map<
		string,
		{ request: ObservationRequest; show: (json: string) => void }
	>();
	const views = new Map<string, Rows>();
	let search: Extract<WindowRequest, { type: "searchWindow" }> | undefined;
	const drafts = new Map<string, FormDraft>();
	const next = new Map<string, { accountId: string; guard: ItemEditGuard }>();
	let revision = 0;
	let live = true;
	function publish(value: RuntimeProjection) {
		if (!live) return;
		for (const { request, show } of observers.values()) {
			if (
				request.type === value.type &&
				(request.type !== "items" ||
					(value.type === "items" &&
						value.value.accountId === request.accountId))
			)
				show(JSON.stringify(value));
		}
	}
	function status(): RuntimeProjection {
		return {
			type: "runtimeStatus",
			value: {
				accountId: null,
				revision: String(revision),
				closed: !live,
				accounts: live
					? state.accounts.map(({ accountId, offline }) => {
							const label = accountLabel(state.accounts, accountId);
							return {
								offline,
								accountId,
								access: "unlocked",
								replicaRevision: String(revision),
								hidesWebsiteIcons:
									preferences?.getItem(iconsKey(accountId)) === "off",
								displayIdentity: {
									email: label ?? "",
									name: label ?? "",
									serverUrl: "",
									secretKeyHint: "",
									teamAvatarUrl: null,
									teamName: null,
								},
							};
						})
					: [],
			},
		};
	}
	const guardOf = (id: string, itemId: string) => {
		const guard = views
			.get(id)
			?.rows.find((r) => r.item.itemId === itemId)?.guard;
		if (!guard) throw unavailable();
		return guard;
	};
	async function browse(
		accountId: string,
		where?: Partial<Website>,
		options: Partial<Extract<BrowserAction, { type: "browse" }>> = {},
		signal?: AbortSignal,
	) {
		// A save offer or an inline list can also refresh these rows. Keep
		// asking for the visible search until the popup clears or closes it.
		const visible = search?.accountId === accountId ? search : undefined;
		const result = await ask(
			accountId,
			{
				type: "browse",
				query: visible?.query ?? null,
				vaultId: visible?.vaultId ?? null,
				include: null,
				category: null,
				...options,
			},
			where,
			signal,
		);
		if (result.type !== "rows" || !live || signal?.aborted) throw unavailable();
		if ((search?.accountId === accountId ? search : undefined) !== visible)
			throw unavailable();
		const previous = views.get(accountId);
		if (
			JSON.stringify(previous?.rows) !== JSON.stringify(result.rows) ||
			JSON.stringify(previous?.vaults) !== JSON.stringify(result.vaults)
		) {
			views.set(accountId, result);
			publish({
				type: "items",
				value: viewOf(accountId, result, String(++revision)),
			});
		}
		return result;
	}
	const all = (id: string | null) =>
		[...ids].sort((a, b) => Number(b === id) - Number(a === id));
	async function request(
		q: RuntimeRequest | WindowRequest,
		signal?: AbortSignal,
	) {
		if (!live || signal?.aborted) throw unavailable();
		const id = ("accountId" in q ? q.accountId : null) ?? ids[0];
		if (!id || !ids.includes(id)) throw unavailable();
		const website = "website" in q ? (q.website as Website) : undefined;
		const call = (action: BrowserAction, where?: Partial<Website>) =>
			ask(
				id,
				action,
				"receipt" in q && typeof q.receipt === "string"
					? { receipt: q.receipt }
					: (where ?? website),
				signal,
			);
		const item = (itemId: string) =>
			"guard" in q && q.guard
				? (q.guard as ItemEditGuard)
				: guardOf(id, itemId);
		const write = async (action: BrowserAction, where?: Partial<Website>) => {
			const answer = await call(action, where);
			if (answer.type === "accepted")
				await browse(id, undefined, { include: answer.itemId }).catch(() => {});
			return answer;
		};
		switch (q.type) {
			case "searchWindow": {
				search = q.query.trim() || q.vaultId ? q : undefined;
				const { hits, vaults } = await browse(
					id,
					undefined,
					{ query: q.query, vaultId: q.vaultId ?? null },
					signal,
				);
				return {
					hits,
					counts: Object.fromEntries(
						vaults.map((v) => [v.vaultId, v.itemCount]),
					),
				} satisfies WindowSearch;
			}
			case "detailsWindow":
				return call({ type: "details", guard: q.guard });
			case "editWindow":
				return call({ type: "editLogin", guard: q.guard });
			case "findLogins": {
				const origin = new URL(q.address).origin;
				const found = await Promise.all(
					ids.map(async (account) => {
						const result = await ask(
							account,
							{
								type: "browse",
								query: null,
								vaultId: null,
								include: null,
								category: null,
							},
							{ origin },
							signal,
						);
						if (result.type !== "rows") throw unavailable();
						if (!views.has(account)) {
							views.set(account, result);
							publish({
								type: "items",
								value: viewOf(account, result, String(++revision)),
							});
						}
						const versions = new Map(
							result.rows.map((row) => [row.item.itemId, row.guard]),
						);
						const logins = result.logins.logins.flatMap((login) => {
							const guard = versions.get(login.itemId);
							return guard ? [{ ...login, guard }] : [];
						});
						return { ...result.logins, logins };
					}),
				);
				const logins = found.flatMap((v) => v.logins);
				return {
					type: "loginsFound",
					logins: {
						logins,
						sameHost: found.flatMap((v) => v.sameHost ?? []),
						isPortOpen: found.some((v) => v.isPortOpen),
						similar: found.find((v) => v.similar)?.similar,
					},
				};
			}
			case "fillIn": {
				const guard = item(q.itemId);
				const where = website ?? {
					origin: q.address,
					...(q.place ? { tabId: Number(q.place) } : {}),
				};
				const result = await call(
					{
						type: "fillFields",
						guard,
						shownOrigin: q.address,
						confirmedFor: q.isForeign ? q.address : null,
						place: q.place,
						wanted: q.wanted,
					},
					where,
				);
				if (q.place) {
					if (result.type === "filledIn" && result.hasMore)
						next.set(q.place, { accountId: id, guard });
					else next.delete(q.place);
				}
				return result;
			}
			case "fillInNext": {
				const choice = next.get(q.place);
				if (!choice) return { type: "filledIn", values: [], hasMore: false };
				const result = await ask(
					choice.accountId,
					{
						type: "continueFill",
						guard: choice.guard,
						wanted: q.wanted,
						userName: q.userName,
						place: q.place,
					},
					{ origin: q.address, tabId: Number(q.place) },
					signal,
				);
				if (result.type !== "filledIn" || !result.hasMore) next.delete(q.place);
				return result;
			}
			case "findShownForms": {
				const forms = await Promise.all(
					ids.map(async (account) => {
						const r = await ask(
							account,
							{
								type: "findShownForms",
								address:
									new URL(q.address).origin + new URL(q.address).pathname,
							},
							{ origin: new URL(q.address).origin },
							signal,
						);
						return r.type === "shownForms" ? r.forms : [];
					}),
				);
				return { type: "shownForms", forms: forms.flat() };
			}
			case "findServerLogins": {
				const origin = new URL(q.address).origin;
				const results = await Promise.all(
					all(q.accountId).map(async (account) => {
						const r = await ask(
							account,
							{ type: "findServerLogins" },
							{ origin },
							signal,
						);
						if (r.type !== "serverLogins") throw unavailable();
						return {
							...r.answer,
							logins: r.answer.logins.map((login) => ({
								...login,
								guard: r.guards.find((g) => g.itemId === login.itemId),
							})),
						};
					}),
				);
				return {
					type: "serverLogins",
					answer: {
						logins: results.flatMap((r) => r.logins),
						own: results.find((r) => r.own)?.own,
						place: results.find((r) => r.place)?.place,
					},
				};
			}
			case "useServerLogin":
				return call(
					{
						type: q.type,
						guard: item(q.itemId),
					},
					{ origin: new URL(q.address).origin },
				);
			case "findWhatToSave": {
				const { address: origin, userName, password } = q.typed;
				const landing = new URL(q.page).origin;
				const logins: (LoginForPage & { guard: ItemEditGuard })[] = [];
				let destination: { accountId: string; vaultId: string } | undefined;
				for (const accountId of all(q.accountId)) {
					const answer = await ask(
						accountId,
						{ type: "savePlaces", submittedOrigin: origin, userName, password },
						{ origin: landing },
						signal,
					);
					if (answer.type === "elsewhere")
						return { type: "whatToSave", answer: { type: "elsewhere" } };
					if (answer.type !== "places") throw unavailable();
					if (answer.known)
						return { type: "whatToSave", answer: { type: "nothing" } };
					for (const {
						guard,
						title,
						userName,
						vaultName,
						vaultId,
						shared,
					} of answer.places) {
						if (!guard) {
							destination ??= { accountId, vaultId };
							continue;
						}
						logins.push({
							accountId,
							title,
							userName,
							vaultName,
							vaultId,
							itemId: guard.itemId,
							address: origin,
							isExact: true,
							losesEncryption: false,
							canAddAddress: false,
							otherPeople: shared ? 1 : 0,
							guard,
						});
					}
				}
				return {
					type: "whatToSave",
					answer: logins.length
						? { type: "changed", logins }
						: destination
							? { type: "new", ...destination }
							: { type: "nothing" },
				};
			}
			case "createItem":
				if (q.draft.category !== "login") throw unavailable();
				return write({
					type: "createLogin",
					automatic: "automatic" in q && q.automatic === true,
					vaultId: q.vaultId,
					data: q.draft.data,
				});
			case "updateItem":
				if (q.draft.category !== "login") throw unavailable();
				return write({
					type: "updateLogin",
					guard: q.guard,
					data: q.draft.data,
					targetVaultId: q.targetVaultId ?? null,
				});
			case "checkItemDraft":
				if (q.draft.category !== "login") throw unavailable();
				return call({
					type: "checkItemDraft",
					guard: q.guard,
					data: q.draft.data,
				});
			case "setLoginPassword": {
				const guard = item(q.itemId);
				return write(
					q.password
						? { type: "changePassword", guard, password: q.password }
						: { type: "undoPassword", guard },
				);
			}
			case "setLoginCode":
				return write({ type: q.type, guard: item(q.itemId), link: q.link });
			case "setLoginAddress":
				return write({
					type: q.type,
					guard: item(q.itemId),
					address: q.address,
					belongs: q.belongs,
				});
			case "moveItem":
				return write({
					type: q.type,
					guard: item(q.itemId),
					targetVaultId: q.targetVaultId,
				});
			case "trashItem":
				return write({ type: q.type, guard: item(q.itemId) });
			case "noteItemUsed":
			case "itemTotp":
				return call({ type: q.type, guard: item(q.itemId) });
			case "readItemValue":
				return call({ type: q.type, guard: item(q.itemId), step: q.step });
			case "noteShownForm":
				return call({ type: q.type, address: q.address, form: q.form });
			case "makePassword":
				return call({ type: q.type, recipe: q.recipe });
			case "noteMadePassword":
				return call({
					type: q.type,
					password: q.password,
					address: q.address,
					waitsFor: q.waitsFor,
				});
			case "suggestItemValues":
				return call({ type: q.type, vaultId: q.vaultId, written: q.written });
			case "countTwins":
				return call({
					type: q.type,
					vaultId: q.vaultId,
					title: q.title,
					category: q.category,
				});
			case "readTotpLink":
				return call({ type: q.type, link: q.link });
			case "readMadePasswords":
			case "readQuietWebsites":
			case "readServerSignIns":
			case "recordActivity":
				return call({ type: q.type });
			case "setWebsiteIcons":
				if (!preferences) throw unavailable();
				preferences.setItem(iconsKey(id), q.isOn ? "on" : "off");
				revision++;
				publish(status());
				return { type: "noted" };
			case "setQuietWebsite":
				return call({ type: q.type, address: q.address, isQuiet: q.isQuiet });
			case "setServerSignIn":
				return call({
					type: q.type,
					address: q.address,
					guard: q.itemId ? item(q.itemId) : null,
				});
			case "keepDraft":
				drafts.set(id, {
					place: q.place,
					content: q.content,
					vaultId: q.vaultId,
				});
				return { type: "noted" };
			case "dropDraft":
				drafts.delete(id);
				return { type: "noted" };
			case "readDraft":
				return { type: "draftRead", draft: drafts.get(id) };
			default:
				throw unavailable();
		}
	}
	const transport: RuntimeTransport = {
		async observe(key, json, show) {
			const q: ObservationRequest = JSON.parse(json);
			if (!live) throw unavailable();
			observers.set(key, { request: q, show });
			if (q.type === "runtimeStatus") return show(JSON.stringify(status()));
			if (q.type !== "items" || !ids.includes(q.accountId)) throw unavailable();
			const before = views.get(q.accountId);
			const current = await browse(q.accountId);
			// Every subscription gets an initial frame, even when another caller won the race.
			if (before === views.get(q.accountId))
				show(
					JSON.stringify({
						type: "items",
						value: viewOf(q.accountId, current, String(revision)),
					}),
				);
		},
		async unobserve(key) {
			observers.delete(key);
		},
		async request(_, json, options) {
			const value = await request(JSON.parse(json), options?.signal);
			if (
				!live ||
				options?.signal?.aborted ||
				("type" in value && value.type === "refused")
			)
				throw unavailable();
			return { json: JSON.stringify({ type: "succeeded", value }) };
		},
		async close() {
			live = false;
			for (const entry of observers.values())
				if (entry.request.type === "runtimeStatus")
					entry.show(JSON.stringify(status()));
			observers.clear();
			drafts.clear();
			views.clear();
			search = undefined;
			next.clear();
		},
	};
	return {
		transport,
		browse,
		guardOf,
		clearSearch() {
			search = undefined;
		},
		refreshContact(next: State) {
			if (!live || next.epoch !== state.epoch) return false;
			state.accounts = next.accounts;
			publish(status());
			return true;
		},
		async wasGenerated(accountId: string, password: string, origin: string) {
			const answer = await ask(
				accountId,
				{ type: "wasGenerated", password },
				{ origin },
			);
			return answer.type === "generated" && answer.matches;
		},
	};
}
