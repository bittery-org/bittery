import { getFaviconUrl } from "@bittery/shared/favicon";
import type { ItemCategory } from "@bittery/shared/types";
import { Tile } from "@bittery/ui";
import {
	IconCreditCard,
	IconFileText,
	IconIdCard,
	IconSmartphone,
} from "@bittery/ui/icons";
import { isLocalServer } from "../local-server";
import { usePlatform, useServerPicture } from "../platform";
import { cardMark } from "./card-mark";
import { type Item, useItems } from "./items-provider";

/** What stands on the tile of an Item that has no picture. */
export const itemSigns: Partial<Record<ItemCategory, typeof IconFileText>> = {
	"secure-note": IconFileText,
	"credit-card": IconCreditCard,
	identity: IconIdCard,
	totp: IconSmartphone,
};

/**
 * The picture of an Item: the mark of its website, the sign of its kind, or its first letter. Every mark of a
 * website is loaded here, and none if the person does not want that.
 */
export function ItemTile({
	item,
	className,
}: {
	item: Pick<Item, "title" | "category" | "url" | "cardNumber">;
	className?: string;
}) {
	const { serverUrl, pictureKey } = usePlatform();
	const { hidesWebsiteIcons } = useItems();
	const mark = (url: string) =>
		hidesWebsiteIcons || isLocalServer(serverUrl)
			? null
			: getFaviconUrl(url, serverUrl, pictureKey);
	const picture = useServerPicture(
		item.url ? mark(item.url) : cardMark(item.cardNumber),
	);
	const Sign = itemSigns[item.category];
	return (
		<Tile
			name={item.title}
			picture={picture}
			sign={Sign && <Sign />}
			className={className}
		/>
	);
}
