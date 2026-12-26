import { cn, Tile } from "@bittery/ui";
import {
	IconCreditCard,
	IconFileText,
	IconGlobe,
	IconIdCard,
	IconSmartphone,
} from "@bittery/ui/icons";
import { type ReactNode, useEffect, useState } from "react";
import { ItemTile } from "../item-tile";
import type { Draft } from "./draft";

/** An address that is written to its end. Before that there is no picture to ask for. */
const WHOLE = /^\s*(https?:\/\/)?[^\s/?#:]+\.[a-z]{2,}([/?#]|\s*$)/i;
/** As long as somebody writes an address, each letter would ask for another picture. */
const SETTLED_MS = 350;

const signs: Record<Draft["category"], ReactNode> = {
	login: <IconGlobe />,
	totp: <IconSmartphone />,
	"credit-card": <IconCreditCard />,
	"secure-note": <IconFileText />,
	identity: <IconIdCard />,
};

/** The picture that the Item will have in the list, as far as it is known by now. */
export function EntryPicture({
	draft,
	isSmall,
}: {
	draft: Draft;
	/** As large as in a row. */
	isSmall: boolean;
}) {
	const { title, url, cardNumber } = draft.text;
	const settledUrl = useSettled(url);
	const isNothingYet = title.trim() === "" && cardNumber === "";
	const look = isSmall ? "" : "[--spacing-tile:3.25rem] text-big";
	return isNothingYet ? (
		<Tile
			name=""
			sign={signs[draft.category]}
			className={cn(look, "opacity-70", !isSmall && "[&_.lucide]:size-5")}
		/>
	) : (
		<ItemTile
			item={{
				title: title.trim(),
				category: draft.category,
				url: WHOLE.test(settledUrl) ? settledUrl : undefined,
				cardNumber: cardNumber.replace(/\s/g, "") || undefined,
			}}
			className={cn(look, !isSmall && "[&_.lucide]:size-5")}
		/>
	);
}

function useSettled(value: string): string {
	const [settled, setSettled] = useState(value);
	useEffect(() => {
		const timer = setTimeout(() => setSettled(value), SETTLED_MS);
		return () => clearTimeout(timer);
	}, [value]);
	return settled;
}
