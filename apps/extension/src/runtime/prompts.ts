import type {
	BrowserAction,
	BrowserAnswer,
	BrowserPasskeyChoice,
	SavePlace,
} from "@bittery/client-runtime/protocol";
import type { createAppLink, State } from "./app-link";
import { activePage, samePage, type Target, website } from "./page";
import { type PasskeyOutcome, readQuestion } from "./passkey-messages";
import type { Choice, PromptView } from "./window-messages";

interface Prompt {
	view: PromptView;
	signal: AbortSignal;
	choose(choice: Choice): Promise<void>;
	closed(): void;
}

/** One question at a time. Only the worker sees the WebAuthn challenge. */
export function createPrompts(
	app: ReturnType<typeof createAppLink>,
	hasWindow: () => boolean,
) {
	let current: AbortController | undefined;
	let waiting: Prompt | undefined;
	let tab: number | undefined;
	function cancel() {
		current?.abort();
	}
	const moved = ({ tabId, frameId }: { tabId: number; frameId: number }) => {
		if (tabId === tab && frameId === 0) cancel();
	};
	chrome.webNavigation.onBeforeNavigate.addListener(moved);
	chrome.webNavigation.onHistoryStateUpdated.addListener(moved);
	chrome.webNavigation.onReferenceFragmentUpdated.addListener(moved);
	chrome.tabs.onRemoved.addListener((id) => {
		if (id === tab) cancel();
	});
	chrome.tabs.onActivated.addListener(cancel);

	function begin(
		source: Target,
		state: State,
		deliver?: (outcome: PasskeyOutcome) => void,
	) {
		let reply = deliver;
		const controller = new AbortController();
		const { signal } = controller;
		current = controller;
		tab = source.page.tabId;
		const timer = setTimeout(() => controller.abort(), 90_000);
		signal.addEventListener("abort", () => {
			clearTimeout(timer);
			if (current === controller) {
				current = undefined;
				waiting = undefined;
				tab = undefined;
			}
			reply?.({ type: "refused" });
		});
		function destination({
			place,
			accountId,
		}: {
			place: SavePlace;
			accountId: string;
		}) {
			const { title, userName, vaultName, shared, guard } = place;
			const label = state.accounts.find(
				(account) => account.accountId === accountId,
			)?.label;
			return {
				title,
				userName,
				vaultName,
				shared,
				existing: !!guard,
				label,
				color: place.color,
				icon: place.icon,
			};
		}
		function finish(outcome?: PasskeyOutcome) {
			if (signal.aborted) return;
			const answer = reply;
			reply = undefined;
			controller.abort();
			if (outcome) answer?.(outcome);
		}
		const stillHere = async () =>
			samePage(source, await activePage()) &&
			!signal.aborted &&
			state === app.state;
		const act = (accountId: string, action: BrowserAction) =>
			app.act(state, source.page, accountId, action, signal);
		const show = async (
			view: PromptView,
			action: (index: number) => Promise<BrowserAnswer>,
		) => {
			if (!(await stillHere()) || hasWindow())
				return finish({ type: "browser" });
			// When Desktop takes focus for verification Chrome closes its popup. The page Port,
			// its navigation and Desktop's own prompt still bound that request.
			let inDesktop = false;
			let chosen = false;
			waiting = {
				view,
				signal,
				closed() {
					if (!inDesktop) controller.abort();
				},
				async choose(choice) {
					if (chosen || signal.aborted) return;
					chosen = true;
					if (choice.type === "browser") return finish({ type: "browser" });
					if (choice.type !== "choose") return controller.abort();
					try {
						if (!(await stillHere())) return controller.abort();
						inDesktop = view.type === "passkey" && view.verify;
						const result = await action(choice.index);
						if (!(await stillHere())) return controller.abort();
						if (
							result.type === "created" ||
							result.type === "used" ||
							result.type === "exists"
						)
							return finish(result);
						finish({ type: "refused" });
					} catch {
						controller.abort();
					}
				},
			};
			await chrome.action.openPopup();
			setTimeout(() => {
				if (waiting?.signal === signal) controller.abort();
			}, 5000);
		};
		return {
			destination,
			signal,
			finish,
			stillHere,
			act,
			show,
			abort: () => controller.abort(),
		};
	}

	function passkey(port: chrome.runtime.Port) {
		const source = website(port.sender);
		if (!source) return port.disconnect();
		const state = app.state;
		let gone = false;
		let used = false;
		let abort: (() => void) | undefined;
		const reply = (outcome: PasskeyOutcome) => {
			if (!gone) port.postMessage(outcome);
		};
		port.onDisconnect.addListener(() => {
			gone = true;
			abort?.();
		});
		port.onMessage.addListener(async (message: unknown) => {
			if (used || gone) return;
			used = true;
			const question =
				JSON.stringify(message).length < 48_000
					? readQuestion(message)
					: undefined;
			if (
				!question ||
				current ||
				hasWindow() ||
				!state?.accounts.length ||
				state !== app.state
			)
				return reply({ type: "browser" });
			const task = begin(source, state, reply);
			abort = task.abort;
			try {
				if (!(await task.stillHere())) return task.abort();
				const choices: BrowserPasskeyChoice[] = [];
				for (const { accountId } of state.accounts) {
					const result = await task.act(accountId, {
						type: "passkeys",
						question,
					});
					if (result.type === "choices") choices.push(...result.choices);
				}
				if (!choices.length) return task.finish({ type: "browser" });
				await task.show(
					{
						type: "passkey",
						origin: source.page.origin,
						creating: question.kind === "create",
						verify: question.mustVerify,
						choices: choices.map(task.destination),
					},
					async (index) => {
						const choice = choices[index];
						if (!choice) return { type: "refused" };
						return task.act(choice.accountId, {
							type: "choosePasskey",
							question,
							choice,
						});
					},
				);
			} catch {
				task.abort();
			}
		});
	}

	return {
		cancel,
		passkey,
		take() {
			const result = waiting;
			waiting = undefined;
			return result;
		},
	};
}
