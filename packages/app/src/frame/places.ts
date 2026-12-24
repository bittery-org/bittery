import type { m as messages } from "@bittery/i18n/paraglide/messages";
import { IconPasskey, IconShield, IconUsers } from "@bittery/ui/icons";

type Messages = typeof messages;

/** The three places of the app, in the header and in the bar of the phone. */
export const places = [
	{ to: "/vaults", label: (m: Messages) => m.items(), Sign: IconPasskey },
	{ to: "/security", label: (m: Messages) => m.security(), Sign: IconShield },
	{ to: "/team", label: (m: Messages) => m.nav_item_team(), Sign: IconUsers },
] as const;
