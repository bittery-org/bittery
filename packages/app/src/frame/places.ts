import type { m as messages } from "@bittery/i18n/paraglide/messages";
import { IconPasskey, IconShield, IconUsers } from "@bittery/ui/icons";

type Messages = typeof messages;

/** They lie below the Items in their address, but they belong to none of the three places. */
const ASIDE: readonly string[] = ["/vaults/links", "/vaults/trash"];
export const isAside = (pathname: string) => ASIDE.includes(pathname);

/** The three places of the app, in the header and in the bar of the phone. */
export const places = [
	{ to: "/vaults", label: (m: Messages) => m.items(), Sign: IconPasskey },
	{ to: "/security", label: (m: Messages) => m.security(), Sign: IconShield },
	{ to: "/team", label: (m: Messages) => m.nav_item_team(), Sign: IconUsers },
] as const;
