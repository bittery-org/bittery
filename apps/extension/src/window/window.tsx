/** The small window at the sign of Bittery. All of it runs on the Runtime in the offscreen document. */

import "./window.css";
import {
	ItemsProvider,
	PlatformProvider,
	TellLanguage,
} from "@bittery/app/for-extension";
import type { RuntimeClient } from "@bittery/client-runtime/client";
import { deriveActiveAccountDisplayIdentity } from "@bittery/client-runtime/presentation";
import {
	RuntimeProvider,
	useRuntimeClient,
	useRuntimeSession,
} from "@bittery/client-runtime/react";
import { createApiClientForServer } from "@bittery/shared/api-client-factory";
import { Spinner, setHostClipboard, Toaster } from "@bittery/ui";
import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { type ReactNode, useMemo, useState } from "react";
import { createRoot } from "react-dom/client";
import { I18nProvider, useI18n } from "@/providers/i18n-provider";
import {
	type OpenQuestion,
	PasskeyQuestionPage,
} from "@/runtime/passkey-question";
import { AppProvider, tellApp, useApp, useAppState } from "./app";
import { copyInRuntime } from "./copy";
import { Inside } from "./inside";
import { Locked } from "./locked";
import { type OpenServerQuestion, ServerQuestionPage } from "./server-question";
import { Start } from "./start";

/** Core needs no more than this to tell use from no use. */
const ACTIVITY_EVERY_MS = 5_000;

export function showWindow(
	root: HTMLElement,
	client: RuntimeClient,
	question: OpenQuestion | null,
	server: OpenServerQuestion | null,
): void {
	const close = () => window.close();
	reportActivity(client);
	setHostClipboard(copyInRuntime);
	createRoot(root).render(
		<QueryClientProvider client={new QueryClient()}>
			<RuntimeProvider client={client}>
				<I18nProvider>
					<TellLanguage />
					<WithApp>
						{question ? (
							<PasskeyQuestionPage
								client={client}
								question={question}
								onCancel={close}
							/>
						) : server ? (
							<ServerQuestionPage {...server} />
						) : (
							<Pages />
						)}
					</WithApp>
					<Toaster />
				</I18nProvider>
			</RuntimeProvider>
		</QueryClientProvider>,
	);
}

function reportActivity(client: RuntimeClient): void {
	let reportedAt = 0;
	const report = () => {
		const { state, accountId } = client.session().getSnapshot();
		const now = Date.now();
		if (state !== "unlocked" || accountId === null) return;
		if (Math.abs(now - reportedAt) < ACTIVITY_EVERY_MS) return;
		reportedAt = now;
		void client.recordActivity(accountId).catch(() => {});
		void tellApp({ type: "use" });
	};
	for (const type of ["pointerdown", "pointermove", "keydown", "wheel"])
		window.addEventListener(type, report, { capture: true, passive: true });
}

const WithApp = ({ children }: { children: ReactNode }) => (
	<AppProvider value={useAppState()}>{children}</AppProvider>
);

function Pages() {
	const { m } = useI18n();
	const session = useRuntimeSession();
	const app = useApp();
	const identity = deriveActiveAccountDisplayIdentity(session);
	const serverUrl = identity?.serverUrl ?? "";
	const runtime = useRuntimeClient();
	/** Whose sign-in stands there although there is an open Account. */
	const [signsIn, setSignsIn] = useState<"another" | "again" | null>(null);
	const pictureKey = identity?.pictureKey ?? undefined;
	const platform = useMemo(
		() => platformOf(serverUrl, pictureKey, () => setSignsIn("again")),
		[serverUrl, pictureKey],
	);
	const add = () => setSignsIn("another");
	const other = session.accounts.find(
		({ accountId, access }) =>
			accountId !== session.accountId && access !== "signedOut",
	);
	if (signsIn)
		return (
			<Start
				account={signsIn === "again" ? identity : null}
				onDone={() => setSignsIn(null)}
				onCancel={() => setSignsIn(null)}
			/>
		);
	switch (
		session.state === "locked" && app === null ? "loading" : session.state
	) {
		case "loading":
			return (
				<div className="grid min-h-94 animate-late place-items-center text-ink-quiet">
					<Spinner className="size-5" />
				</div>
			);
		case "unavailable":
			return (
				<p role="alert" className="p-8 text-center text-ink-soft">
					{m.window_stopped()}
				</p>
			);
		case "locked":
			return <Locked key={session.accountId} onAddAccount={add} />;
		case "unlocked":
			return (
				<PlatformProvider platform={platform}>
					<ItemsProvider>
						<Inside
							key={session.accountId}
							name={identity?.name || identity?.email || ""}
							onAddAccount={add}
						/>
					</ItemsProvider>
				</PlatformProvider>
			);
		default:
			return (
				<Start
					key={session.accountId}
					account={identity}
					onCancel={other && (() => runtime.selectAccount(other.accountId))}
				/>
			);
	}
}

const platformOf = (
	serverUrl: string,
	pictureKey: string | undefined,
	onNewAddress: () => void,
) => ({
	serverUrl,
	pictureKey,
	onNewAddress,
	publicApi: () =>
		createApiClientForServer(serverUrl, undefined, {
			clientPlatform: "extension",
		}),
	invitationUrl: (token: string) => `${serverUrl}/invite#${token}`,
	// The window shows no files.
	openFile: async () => {},
	onLogOut: () => {},
});
