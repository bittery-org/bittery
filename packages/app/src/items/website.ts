import { getDomainFromUrl, withProtocol } from "@bittery/shared/favicon";
import type { Item } from "./items-provider";
import { isServerAddress } from "./steps";

/** A port belongs to a website when the address says HTTP or HTTPS. */
export function websiteOf({
	url,
}: Pick<Item, "url">): { name: string; href: string } | null {
	if (!url || (url.includes(":") && !/^https?:\/\//i.test(url))) return null;
	const name = getDomainFromUrl(url);
	if (!name || isServerAddress(name)) return null;
	return { name, href: withProtocol(url) };
}
