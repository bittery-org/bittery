import {
	ItemsProvider,
	PlatformProvider,
	TellLanguage,
} from "@bittery/app/for-extension";
import {
	createRuntimeClient,
	createWebActiveAccountStorage,
} from "@bittery/client-runtime/client";
import {
	RuntimeProvider,
	useRuntimeSession,
} from "@bittery/client-runtime/react";
import { Chooser, Tile, Toaster } from "@bittery/ui";
import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { FaceSign } from "../look/vault";
import { connectToRuntime } from "../runtime/wake";
import { createWindowTransport, WINDOW_PORT } from "../runtime/window-port";
import { onCommand, tellApp, useIsReadable, WindowContext } from "./app";
import { ChosenRow } from "./chosen-row";
import { goOnCopying } from "./copy";
import { Inside } from "./inside";
import {
	type OpenServerQuestion,
	openServerQuestion,
	ServerQuestionPage,
} from "./server-question";
import "./window.css";
import { I18nProvider, useI18n } from "@bittery/i18n/react/browser";
import { Button, Spinner } from "@bittery/ui";
import { IconLaptop, IconLock } from "@bittery/ui/icons";
import { useEffect, useState } from "react";
import { createRoot } from "react-dom/client";
import { applyTheme, chooseTheme } from "../lib/theme";
import type { Choice, Screen } from "../runtime/window-messages";
import { Asking } from "./frame";

export function openWindow(port: chrome.runtime.Port) {
	applyTheme();
	const element = document.getElementById("root");
	if (!element) return;
	const root = createRoot(element);
	const render = (screen: Screen) => {
		if (screen.view.type === "close") {
			window.close();
			return;
		}
		chooseTheme(screen.colors);
		onCommand((command) =>
			port.postMessage({ ...command, version: screen.version }),
		);
		root.render(
			<I18nProvider>
				<Popup
					key={screen.version}
					screen={screen}
					send={(choice) => port.postMessage(choice)}
				/>
			</I18nProvider>,
		);
	};
	port.onMessage.addListener(render);
	port.onDisconnect.addListener(() => {
		root.unmount();
		window.close();
	});
}

function Popup({
	screen: { view, version },
	send,
}: {
	screen: Screen;
	send: (choice: Choice) => void;
}) {
	const { m } = useI18n();
	// A site may time a WebAuthn request to coincide with another click.
	const ready = useIsReadable();
	const [chosen, setChosen] = useState(0);
	if (view.type === "missing")
		return (
			<Asking
				isDoor
				title={m.window_missing()}
				picture={<IconLaptop />}
				text={m.window_missing_text()}
			>
				<Button
					size="wide"
					variant="main"
					onClick={() => send({ type: "retry", version })}
				>
					{m.try_again()}
				</Button>
				<Button
					variant="quiet"
					className="mt-2"
					onClick={() =>
						chrome.tabs.create({
							url: "https://github.com/bittery-org/bittery/releases/latest",
						})
					}
				>
					{m.window_download()}
				</Button>
				<p className="mt-3 text-pretty text-ink-soft text-small">
					{m.window_missing_web()}
				</p>
			</Asking>
		);
	if (view.type === "connect")
		return (
			<Asking isDoor title={m.window_welcome()} text={m.window_welcome_text()}>
				<Button
					size="wide"
					variant="main"
					disabled={!ready || view.asking === "asking"}
					onClick={() => send({ type: "connect", version })}
				>
					<IconLaptop />
					{view.asking === "asking"
						? m.window_connect_asks()
						: m.window_connect()}
				</Button>
				{view.asking === "declined" && (
					<p role="alert" className="mt-3 text-small">
						{m.window_connect_refused()}
					</p>
				)}
			</Asking>
		);
	if (view.type === "locked")
		return (
			<Asking
				isDoor
				title={m.unlock_locked()}
				picture={<IconLock />}
				text={m.window_app_text_password()}
			>
				<Button
					size="wide"
					variant="main"
					disabled={!ready}
					onClick={() => send({ type: "unlock", version })}
				>
					{m.window_unlock_desktop()}
				</Button>
			</Asking>
		);
	if (view.type === "passkey") {
		const word = view.creating
			? m.ext_passkey_ask_place()
			: m.ext_passkey_ask_account();
		const options = view.choices.map(
			(
				{ userName, title, existing, vaultName, label, color, icon },
				index,
			) => ({
				value: String(index),
				label:
					existing || !view.creating
						? userName || title
						: m.ext_passkey_ask_new_login(),
				detail: [vaultName, existing && title, label]
					.filter(Boolean)
					.join(" · "),
				sign: <FaceSign vault={{ icon, color, imageUrl: null }} look="tile" />,
				isTall: true,
			}),
		);
		return (
			<Asking
				picture={
					<Tile
						name={new URL(view.origin).host}
						className="size-16 text-secret"
					/>
				}
				title={
					view.creating ? m.ext_passkey_ask_create() : m.ext_passkey_ask_use()
				}
				host={view.origin}
				text={view.verify ? m.window_app_password() : undefined}
			>
				<div className="grid gap-3">
					<Chooser
						title={word}
						ask={word}
						options={options}
						value={String(chosen)}
						onChoose={(value) => setChosen(Number(value))}
						trigger={<ChosenRow label={word} choice={options[chosen]} />}
					/>
					{view.creating && view.choices[chosen]?.shared && (
						<p className="text-balance text-ink-soft">
							{m.window_shared_passkey()}
						</p>
					)}
					<Button
						size="wide"
						variant="main"
						disabled={!ready || !view.choices[chosen]}
						onClick={() => send({ type: "choose", index: chosen, version })}
					>
						{view.creating
							? m.vaults_detail_items_form_action_create()
							: m.vaults_signed_out_action_sign_in()}
					</Button>
				</div>
				<Button
					variant="quiet"
					disabled={!ready}
					onClick={() => send({ type: "browser", version })}
				>
					{m.ext_passkey_ask_other_device()}
				</Button>
				<Button
					variant="quiet"
					onClick={() => send({ type: "dismiss", version })}
				>
					{m.ext_passkey_cancel()}
				</Button>
			</Asking>
		);
	}

	if (view.type === "ready")
		return (
			<>
				{view.asking && (
					<p
						className="ground px-4 pt-3 text-small text-ink-soft"
						role={view.asking === "declined" ? "alert" : "status"}
					>
						{view.asking === "declined"
							? m.window_connect_refused()
							: m.window_connect_asks()}
					</p>
				)}
				<Connected epoch={view.epoch} />
			</>
		);
	return (
		<main
			className="ground grid min-h-94 place-items-center text-ink-soft"
			role="status"
		>
			{view.type === "busy" ? (
				<Spinner />
			) : view.type === "changed" ? (
				m.window_changed()
			) : (
				m.window_fill_nothing()
			)}
		</main>
	);
}

const platform = {
	serverUrl: "",
	publicApi: (): never => {
		throw new Error("The browser has no Server connection.");
	},
	invitationUrl: () => "",
	openFile: async () => {},
	onLogOut: () => {},
};

function Connected({ epoch }: { epoch: string }) {
	const [query] = useState(() => new QueryClient());
	const [transport] = useState(() =>
		createWindowTransport(
			() => connectToRuntime(`${WINDOW_PORT}:${epoch}`),
			() => window.close(),
		),
	);
	const [client] = useState(() =>
		createRuntimeClient({
			transport,
			activeAccount: createWebActiveAccountStorage(localStorage),
		}),
	);
	const [question, setQuestion] = useState<OpenServerQuestion | null>();
	useEffect(() => {
		let live = true;
		void Promise.all([openServerQuestion(), goOnCopying()])
			.then(([server]) => {
				if (live) setQuestion(server);
			})
			.catch(() => window.close());
		let last = 0;
		const report = () => {
			const { accountId } = client.session().getSnapshot();
			if (accountId && Date.now() - last > 5000) {
				last = Date.now();
				void client.recordActivity(accountId).catch(() => {});
			}
		};
		const events = ["keydown", "pointerdown", "wheel"];
		for (const type of events)
			window.addEventListener(type, report, { passive: true, capture: true });
		return () => {
			live = false;
			for (const type of events) window.removeEventListener(type, report, true);
			query.clear();
			void transport.close();
		};
	}, [query, client, transport]);
	return (
		<WindowContext.Provider value={transport}>
			<QueryClientProvider client={query}>
				<RuntimeProvider client={client}>
					<TellLanguage />
					{question === undefined ? (
						<Spinner />
					) : question ? (
						<ServerQuestionPage {...question} />
					) : (
						<Pages />
					)}
					<Toaster />
				</RuntimeProvider>
			</QueryClientProvider>
		</WindowContext.Provider>
	);
}
function Pages() {
	const session = useRuntimeSession();
	const identity = session.accounts.find(
		(it) => it.accountId === session.accountId,
	)?.displayIdentity;
	if (session.state !== "unlocked") return <Spinner />;
	return (
		<PlatformProvider platform={platform}>
			<ItemsProvider>
				<Inside
					key={session.accountId}
					name={identity?.name || identity?.email || ""}
					onAddAccount={() => tellApp({ type: "connect" })}
				/>
			</ItemsProvider>
		</PlatformProvider>
	);
}
