import type { RuntimeTransport } from "@bittery/client-runtime/client";
import { createContext, useContext, useEffect, useState } from "react";
import type { WindowRequest } from "../runtime/panel";

export const WindowContext = createContext<Pick<
	RuntimeTransport,
	"request"
> | null>(null);
export function useWindowTransport() {
	const transport = useContext(WindowContext);
	if (!transport) throw new Error("Missing browser connection");
	return transport;
}
export async function windowRequest(
	transport: Pick<RuntimeTransport, "request">,
	request: WindowRequest,
	signal?: AbortSignal,
) {
	const { json } = await transport.request(
		crypto.randomUUID(),
		JSON.stringify(request),
		{ signal },
	);
	return JSON.parse(json).value;
}

type Command = { type: "lock" | "connect" | "open" };
let send: ((command: Command) => void) | undefined;
export function onCommand(handler: typeof send) {
	send = handler;
}
export function tellApp(message: Command) {
	send?.(message);
}
const READABLE_AFTER_MS = 500;

/**
 * A website can choose when the window opens, and whoever is clicking just then means something else. A press
 * that comes too early begins the time anew.
 */
export function useIsReadable(): boolean {
	const [isReadable, setIsReadable] = useState(false);
	useEffect(() => {
		if (isReadable) return;
		let timer: ReturnType<typeof setTimeout>;
		const begin = () => {
			clearTimeout(timer);
			timer = setTimeout(() => setIsReadable(true), READABLE_AFTER_MS);
		};
		begin();
		const stop = new AbortController();
		const options = { signal: stop.signal, capture: true };
		window.addEventListener("pointerdown", begin, options);
		window.addEventListener(
			"keydown",
			({ key }) => key === "Enter" && begin(),
			options,
		);
		return () => {
			clearTimeout(timer);
			stop.abort();
		};
	}, [isReadable]);
	return isReadable;
}
