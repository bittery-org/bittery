import { getFaviconUrl } from "@bittery/shared/favicon";
import type { ItemCategory } from "@bittery/shared/types";
import { Tile } from "@bittery/ui";
import {
	IconCreditCard,
	IconFileText,
	IconIdCard,
	IconSmartphone,
} from "@bittery/ui/icons";
import { usePlatform } from "../platform";
import { cardMark } from "./card-mark";
import type { Item } from "./items-provider";

/** What stands on the tile of an Item that has no picture. */
export const itemSigns: Partial<Record<ItemCategory, typeof IconFileText>> = {
	"secure-note": IconFileText,
	"credit-card": IconCreditCard,
	identity: IconIdCard,
	totp: IconSmartphone,
};

/** The picture of an Item: the mark of its website, the sign of its kind, or its first letter. */
export function ItemTile({
	item,
	className,
}: {
	item: Pick<Item, "title" | "category" | "url" | "cardNumber">;
	className?: string;
}) {
	const { serverUrl, pictureKey } = usePlatform();
	const Sign = itemSigns[item.category];
	return (
		<Tile
			name={item.title}
			picture={
				item.url
					? getFaviconUrl(item.url, 64, serverUrl, pictureKey)
					: cardMark(item.cardNumber)
			}
			sign={Sign && <Sign />}
			className={className}
		/>
	);
}
