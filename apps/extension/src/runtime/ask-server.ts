/**
 * Listens for servers that ask for a login before they show a page. The browser takes the answer only
 * from here, so the password passes this worker, once and without being kept.
 */

import type { FromBrowser, ToBrowser } from "./server-messages";
import { SERVER_PORT } from "./server-messages";

type Asked = chrome.webRequest.OnAuthRequiredDetails;
type Answer = (answer: chrome.webRequest.BlockingResponse) => void;

const PAGES: chrome.webRequest.RequestFilter = {
	urls: ["http://*/*", "https://*/*"],
	types: ["main_frame"],
};

/** Only for the page that somebody has opened themselves, and only if it is the page that asks. */
export function isForPerson({
	type,
	tabId,
	isProxy,
	scheme,
	url,
	challenger,
}: Pick<
	Asked,
	"type" | "tabId" | "isProxy" | "scheme" | "url" | "challenger"
>): boolean {
	const { hostname, port, protocol } = new URL(url);
	const usualPort = protocol === "https:" ? 443 : 80;
	const plain = (host: string) => host.replace(/^\[|\]$/g, "").toLowerCase();
	return (
		type === "main_frame" &&
		tabId >= 0 &&
		!isProxy &&
		["basic", "digest"].includes(scheme.toLowerCase()) &&
		plain(challenger.host) === plain(hostname) &&
		challenger.port === Number(port || usualPort)
	);
}

interface Request {
	port: chrome.runtime.Port;
	answer?: Answer;
	end(): void;
}

const pending = new Map<string, { tabId: number; url: string }>();
export function challenge(tabId: number, origin: string) {
	for (const [requestId, here] of pending) {
		if (here.tabId === tabId && new URL(here.url).origin === origin)
			return { requestId, ...here };
	}
}

export function answerServers(wake: () => Promise<void>): void {
	const requests = new Map<string, Request>();

	const begin = async (requestId: string): Promise<Request> => {
		await wake();
		const port = chrome.runtime.connect({ name: SERVER_PORT });
		// The server shows a page, or sends somebody on to one.
		const arrived = (it: { requestId: string; statusCode: number }) => {
			if (it.requestId !== requestId || it.statusCode === 401) return;
			port.postMessage({ type: "letIn" } satisfies FromBrowser);
			// The next server on the way is a question of its own.
			leave();
			// The document has more to say to the page than this worker has to wait for.
			setTimeout(() => port.disconnect(), 1_000);
		};
		const ended = (it: { requestId: string }) => {
			if (it.requestId === requestId) end();
		};
		const { onBeforeRedirect, onResponseStarted, onErrorOccurred } =
			chrome.webRequest;
		const leave = () => {
			pending.delete(requestId);
			onBeforeRedirect.removeListener(arrived);
			onResponseStarted.removeListener(arrived);
			onErrorOccurred.removeListener(ended);
			if (requests.get(requestId) === request) requests.delete(requestId);
		};
		const end = () => {
			leave();
			request.answer?.({});
			port.disconnect();
		};
		const request: Request = { port, end };
		onBeforeRedirect.addListener(arrived, PAGES);
		onResponseStarted.addListener(arrived, PAGES);
		onErrorOccurred.addListener(ended, PAGES);
		port.onMessage.addListener((message: ToBrowser) => {
			if (message.type !== "answer") return;
			const { answer } = request;
			request.answer = undefined;
			const { credentials } = message;
			answer?.(credentials ? { authCredentials: credentials } : {});
		});
		port.onDisconnect.addListener(end);
		requests.set(requestId, request);
		return request;
	};

	chrome.webRequest.onAuthRequired.addListener(
		(details, answer) => {
			void (async () => {
				const { requestId, tabId, url, realm } = details;
				if (!isForPerson(details)) return answer?.({});
				const { active } = await chrome.tabs.get(tabId);
				if (!active) return answer?.({});
				const request = requests.get(requestId) ?? (await begin(requestId));
				pending.set(requestId, { tabId, url });
				request.answer = answer;
				request.port.postMessage({
					type: "asked",
					tabId,
					address: url,
					realm: realm ?? "",
				} satisfies FromBrowser);
			})().catch(() => answer?.({}));
			return undefined;
		},
		PAGES,
		["asyncBlocking"],
	);
}
