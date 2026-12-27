import "./window.css";
import { I18nProvider, useI18n } from "@bittery/i18n/react/browser";
import { Button, cn, Spinner, Wordmark } from "@bittery/ui";
import { IconKey, IconLaptop, IconLock } from "@bittery/ui/icons";
import { useEffect, useState } from "react";
import { createRoot } from "react-dom/client";
import { applyTheme, chooseTheme } from "../lib/theme";
import { RowWords, rowLine, rowLook } from "../look/row";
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

function httpWarning(origin?: string) {
	if (!origin?.startsWith("http://")) return false;
	const { hostname } = new URL(origin);
	return hostname !== "localhost" && !hostname.endsWith(".localhost");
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
	const [ready, setReady] = useState(false);
	useEffect(() => {
		const timer = setTimeout(() => setReady(true), 500);
		return () => clearTimeout(timer);
	}, []);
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
	if (view.type === "passkey")
		return (
			<Asking
				title={
					view.creating ? m.ext_passkey_ask_create() : m.ext_passkey_ask_use()
				}
				host={view.origin}
				text={view.verify ? m.window_app_password() : undefined}
			>
				{view.choices.map(
					({ userName, title, vaultName, itemId, label }, index) => (
						<button
							type="button"
							className={cn(rowLine, rowLook)}
							key={index}
							disabled={!ready}
							onClick={() => send({ type: "choose", index, version })}
						>
							<IconKey />
							<RowWords
								title={userName || title}
								note={[
									itemId ? title : m.ext_passkey_ask_new_login(),
									vaultName,
								].join(" · ")}
							>
								{label && <small className="block break-all">{label}</small>}
							</RowWords>
						</button>
					),
				)}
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
	if (view.type === "save") {
		const changes = view.places.some((it) => it.itemId);
		return (
			<Asking
				title={changes ? m.save_change_title() : m.save_title()}
				host={view.origin}
				text={view.userName}
			>
				{view.places.map(
					({ itemId, vaultName, title, shared, label }, index) => (
						<button
							type="button"
							className={cn(rowLine, rowLook)}
							disabled={!ready}
							key={index}
							onClick={() => send({ type: "choose", index, version })}
						>
							<IconKey />
							<RowWords
								title={itemId ? title : m.ext_passkey_ask_new_login()}
								note={vaultName}
							>
								{label && <small className="block break-all">{label}</small>}
								{shared && <small>{m.window_shared_warning()}</small>}
							</RowWords>
							<span className="text-brand">
								{itemId ? m.save_change() : m.save()}
							</span>
						</button>
					),
				)}
				{changes && <small className="mt-2">{m.save_change_history()}</small>}
				<Button
					variant="quiet"
					className="mt-2"
					onClick={() => send({ type: "dismiss", version })}
				>
					{m.save_not_now()}
				</Button>
			</Asking>
		);
	}
	return (
		<main className="ground flex min-h-60 flex-col p-3 [--row-edge:0.625rem]">
			<header className="flex items-center justify-between px-2 py-1">
				<Wordmark className="h-5 w-auto text-brand" />
				<Button variant="quiet" onClick={() => send({ type: "lock", version })}>
					<IconLock />
					{m.window_lock()}
				</Button>
			</header>
			{view.type === "ready" ? (
				<>
					<h1 className="my-3 break-all px-2 text-small text-ink-soft">
						{view.origin ?? m.window_app_connected()}
					</h1>
					{!!view.logins.length && httpWarning(view.origin) && (
						<p role="alert" className="mb-3 px-2 text-small text-danger-ink">
							{m.window_http_title()} {m.window_http_text()}
						</p>
					)}
					{!view.logins.length && (
						<p className="m-auto text-balance px-6 text-center text-ink-soft">
							{m.window_empty()}
						</p>
					)}
					{view.logins.map(
						(
							{ title, userName, itemId, accountId, vaultName, label, hasCode },
							index,
						) => (
							<button
								key={accountId + itemId}
								type="button"
								className={cn(rowLine, rowLook)}
								disabled={!ready}
								onClick={() => send({ type: "fill", index, version })}
							>
								<IconKey className="size-tile p-2 text-ink-soft" />
								<RowWords
									title={title}
									note={[
										userName,
										hasCode && m.item_step_code_short(),
										vaultName,
									]
										.filter(Boolean)
										.join(" · ")}
								>
									{label && <small className="block break-all">{label}</small>}
								</RowWords>
								<span className="text-brand text-small">{m.window_fill()}</span>
							</button>
						),
					)}
				</>
			) : (
				<div role="status" className="m-auto text-center text-ink-soft">
					{view.type === "busy" ? (
						<Spinner />
					) : view.type === "changed" ? (
						m.window_changed()
					) : view.type === "saveFailed" ? (
						m.save_failed()
					) : (
						m.window_fill_nothing()
					)}
				</div>
			)}
		</main>
	);
}
