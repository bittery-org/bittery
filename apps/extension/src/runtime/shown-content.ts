/** What somebody showed at this page before. Bittery asks for it only where it reads no login itself. */

import type { ShownForm } from "@bittery/client-runtime/client";
import { findShown, type ShownField } from "../lib/field-detection/shown";
import type { FromShownDesk, ToShownDesk } from "./shown-desk";
import { connectToRuntime, SHOWN_PORT } from "./wake";

/** A page can go on without loading anything new. */
const here = () => location.origin + location.pathname;

/** Nothing while Bittery is locked, so that the page asks again after the unlock. */
let known: { address: string; forms: readonly ShownForm[] } | undefined;

export const knowsShown = () => known?.address === here();

async function ask(question: ToShownDesk): Promise<void> {
	const address = here();
	const port = await connectToRuntime(SHOWN_PORT);
	const forms = await new Promise<FromShownDesk>((resolve) => {
		port.onMessage.addListener(resolve);
		port.onDisconnect.addListener(() => resolve(null));
		port.postMessage(question);
	});
	port.disconnect();
	known = forms ? { address, forms } : undefined;
}

export async function learnShown(): Promise<void> {
	if (!knowsShown()) await ask({ type: "read" });
}

export const rememberShown = (form: ShownForm) =>
	ask({ type: "remember", form });

export const shownFields = (): ShownField[] =>
	knowsShown() ? findShown(known?.forms ?? []) : [];

/** Somebody showed something here, and the page does not look like it any more. */
export const wasShown = () => knowsShown() && (known?.forms.length ?? 0) > 0;
