import type { m as messages } from "@bittery/i18n/paraglide/messages";
import type { ItemCategory } from "@bittery/shared/types";

type Messages = typeof messages;

/** What each kind of Item is called. */
export const kindName: Record<ItemCategory, (m: Messages) => string> = {
	login: (m) => m.item_kind_login(),
	"secure-note": (m) => m.item_kind_note(),
	"credit-card": (m) => m.item_kind_card(),
	identity: (m) => m.item_kind_identity(),
	totp: (m) => m.item_kind_authenticator(),
};
