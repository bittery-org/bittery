/** What somebody showed at this page before. Bittery asks for it only where it reads no login itself. */

import {
	findShown,
	type ShownField,
	type ShownForm,
} from "../lib/field-detection/shown";
import type { ToShownDesk } from "./shown-desk";
import { connectToRuntime, SHOWN_PORT } from "./wake";

/** A page can go on without loading anything new. */
const here = () => location.origin + location.pathname;

let known: { address: string; forms: ShownForm[] } | undefined;

export const knowsShown = () => known?.address === here();

export async function learnShown(): Promise<void> {
	if (knowsShown()) return;
	const address = here();
	const port = await connectToRuntime(SHOWN_PORT);
	const forms = await new Promise<ShownForm[]>((resolve) => {
		port.onMessage.addListener(resolve);
		port.onDisconnect.addListener(() => resolve([]));
		port.postMessage({ type: "read" } satisfies ToShownDesk);
	});
	port.disconnect();
	known = { address, forms };
}

export async function rememberShown(form: ShownForm): Promise<void> {
	const port = await connectToRuntime(SHOWN_PORT);
	port.postMessage({ type: "remember", form } satisfies ToShownDesk);
	const others = knowsShown() ? (known?.forms ?? []) : [];
	known = {
		address: here(),
		forms: [form, ...others.filter((it) => it.form !== form.form)],
	};
}

export const shownFields = (): ShownField[] =>
	knowsShown() ? findShown(known?.forms ?? []) : [];

/** Somebody showed something here, and the page does not look like it any more. */
export const wasShown = () => knowsShown() && (known?.forms.length ?? 0) > 0;
