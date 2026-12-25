/**
 * Keeps what somebody showed at a page, in this browser only. A page hears and changes only what belongs
 * to its own address, and the browser says which one that is.
 */

import { LONGEST_FORM, type ShownForm } from "../lib/field-detection/shown";

type Port = Pick<
	chrome.runtime.Port,
	"postMessage" | "disconnect" | "onMessage" | "sender"
>;

export type ToShownDesk =
	{ type: "read" } | { type: "remember"; form: ShownForm };

const KEY = "bittery:shown-fields";
const MOST_PAGES = 200;
/** A sign-in can go through several forms at one address. */
const MOST_FORMS = 4;

type Page = [address: string, forms: ShownForm[]];

export function createShownDesk(
	storage: Pick<Storage, "getItem" | "setItem" | "removeItem">,
) {
	const read = (): Page[] => {
		try {
			return JSON.parse(storage.getItem(KEY) ?? "[]");
		} catch {
			return [];
		}
	};
	return {
		serveWebsite(port: Port): void {
			const url = URL.parse(port.sender?.url ?? "");
			if (!url) {
				port.disconnect();
				return;
			}
			// What stands behind it can be anything, also something secret.
			const address = url.origin + url.pathname;
			port.onMessage.addListener((message: ToShownDesk) => {
				const pages = read();
				const forms = pages.find(([it]) => it === address)?.[1] ?? [];
				if (Object(message).type === "read") {
					port.postMessage(forms);
					return;
				}
				const form = formFrom(Object(message).form);
				if (!form) return port.disconnect();
				const others = forms.filter((it) => it.form !== form.form);
				const page: Page = [address, [form, ...others].slice(0, MOST_FORMS)];
				const kept = pages.filter(([it]) => it !== address);
				storage.setItem(
					KEY,
					JSON.stringify([page, ...kept].slice(0, MOST_PAGES)),
				);
			});
		},
		/** Without an Account nothing here is of use, and it says where somebody has a login. */
		forget: () => storage.removeItem(KEY),
	};
}

export type ShownDesk = ReturnType<typeof createShownDesk>;

function formFrom(message: unknown): ShownForm | null {
	const { form, userName, password } = Object(message);
	const isPlace = (value: unknown) =>
		value === null || (Number.isInteger(value) && Number(value) >= 0);
	const isForm =
		typeof form === "string" &&
		form.length <= LONGEST_FORM &&
		isPlace(userName) &&
		isPlace(password);
	return isForm ? { form, userName, password } : null;
}
