import { getDomainFromUrl } from "@bittery/shared/favicon";
import type { Item } from "./items-provider";
import { isServerAddress } from "./steps";

/** Where an Item belongs to, if a browser can open it. A server or an address with a port is none. */
export function websiteOf({
	url,
}: Pick<Item, "url">): { name: string; href: string } | null {
	const name = url ? getDomainFromUrl(url) : null;
	if (!url || !name || isServerAddress(name)) return null;
	if (!/^(https?:\/\/)?[^:]+$/.test(url)) return null;
	return { name, href: url.startsWith("http") ? url : `https://${url}` };
}
