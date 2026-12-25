/** What the small window has to do with the desktop app. */

import { useRuntimeSession } from "@bittery/client-runtime/react";
import { createContext, useContext, useEffect, useState } from "react";
import type { FromAppWindow, ToAppWindow } from "../runtime/app-link";
import { APP_WINDOW_PORT, connectToRuntime } from "../runtime/wake";

let connecting: Promise<chrome.runtime.Port> | undefined;

function connected(): Promise<chrome.runtime.Port> {
	connecting ??= connectToRuntime(APP_WINDOW_PORT);
	return connecting;
}

export async function tellApp(message: FromAppWindow): Promise<void> {
	(await connected()).postMessage(message);
}

/** `null` until it is known whether the app opens it by itself. */
const AppContext = createContext<ToAppWindow | null>(null);
export const AppProvider = AppContext.Provider;
export const useApp = () => useContext(AppContext);

/** Listens for as long as the window is there. */
export function useAppState(): ToAppWindow | null {
	const [app, setApp] = useState<ToAppWindow | null>(null);
	useEffect(() => {
		let isHere = true;
		const listen = (message: ToAppWindow) => {
			if (isHere) setApp(message);
		};
		void connected().then((port) => port.onMessage.addListener(listen));
		return () => {
			isHere = false;
		};
	}, []);
	return app;
}

/** Whether the app has the Account of this window. Then both lock and open together. */
export function useIsInApp(): boolean {
	const { accounts, accountId } = useRuntimeSession();
	return accounts.some((it) => it.accountId === accountId && it.inDesktopApp);
}
