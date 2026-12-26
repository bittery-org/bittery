/**
 * What somebody showed at a page, on its way to Core, which keeps it sealed. A page hears only what
 * belongs to its own address, and the browser says which one that is.
 */

import type { RuntimeClient, ShownForm } from "@bittery/client-runtime/client";
import type { FillDesk } from "./fill-desk";
import type { Website } from "./passkey-desk";

type Port = Pick<
	chrome.runtime.Port,
	"postMessage" | "disconnect" | "onMessage" | "sender"
>;

export type ToShownDesk =
	{ type: "read" } | { type: "remember"; form: ShownForm };

/** `null` while Bittery is locked. The page can ask again. */
export type FromShownDesk = readonly ShownForm[] | null;

export function createShownDesk(
	client: Pick<RuntimeClient, "session" | "shownForms" | "noteShownForm">,
	pointing: FillDesk["pointing"],
) {
	const answer = async (
		message: ToShownDesk,
		address: string,
		website: Website,
	): Promise<FromShownDesk> => {
		if (Object(message).type === "remember") {
			// Only while a person shows something there, and for the Account that they fill in from.
			const shows = pointing(website);
			const form = formFrom(Object(message).form);
			if (!shows || !form) throw new Error("Nobody shows anything here.");
			const { accountId } = shows;
			await client.noteShownForm({ accountId, address, form });
		}
		const { accounts } = client.session().getSnapshot();
		if (!accounts.some(({ access }) => access === "unlocked")) return null;
		return client.shownForms(address);
	};
	return {
		serveWebsite(port: Port, website: Website): void {
			const address = port.sender?.url ?? "";
			port.onMessage.addListener((message: ToShownDesk) => {
				void answer(message, address, website).then(
					(forms) => port.postMessage(forms satisfies FromShownDesk),
					() => port.disconnect(),
				);
			});
		},
	};
}

export type ShownDesk = ReturnType<typeof createShownDesk>;

/** Takes over what a page may say, and nothing else that it sent along. */
function formFrom(message: unknown): ShownForm | null {
	const { form, userName, password } = Object(message);
	const isPlace = (value: unknown) =>
		value === null || (Number.isInteger(value) && Number(value) >= 0);
	return typeof form === "string" && isPlace(userName) && isPlace(password)
		? { form, userName, password }
		: null;
}
