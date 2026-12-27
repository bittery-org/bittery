import { LOCAL_ORIGIN } from "@bittery/client-runtime/local-origin";
import { m } from "@bittery/i18n/paraglide/messages";

/** Core supplies the origin. During signup the address still includes its secret part. */
export const isLocalServer = (address: string) =>
	address === LOCAL_ORIGIN || address.startsWith(`${LOCAL_ORIGIN}/`);

export const serverLabel = (address: string) =>
	isLocalServer(address) ? m.desktop_on_this_computer() : new URL(address).host;
