import { matches } from "@bittery/ui";
import { useEffectEvent, useLayoutEffect } from "react";

/*
 * The field for the master password and the search are one thing: when Bittery opens, the field travels
 * to the place of the search, and back when it locks. Both pages only say which element it is.
 */

const TRAVEL_MS = 380;
const FADE_MS = 220;
const EASE = "cubic-bezier(0.22, 1, 0.36, 1)";
/** The next page has to load first. Whoever comes later did not come from there. */
const STILL_ON_ITS_WAY_MS = 1500;

type Place = "lock" | "search";

interface Departure {
	from: Place;
	at: number;
	rect: DOMRect;
	radius: string;
	background: string;
	shadow: string;
	/** The page it leaves, which goes on fading behind it. */
	page: HTMLElement | null;
	pageRect: DOMRect | null;
}

let departure: Departure | null = null;

/** Everything on the new page that comes forward while the field travels. */
const ARRIVING =
	"[data-arrives], .app-header > *, .app-column, .app-shelf, .app-dock, .app-page [data-moves]";

function leave(from: Place, field: HTMLElement) {
	const style = getComputedStyle(field);
	const page = field.closest<HTMLElement>("[data-leaves]");
	departure = {
		from,
		at: performance.now(),
		rect: field.getBoundingClientRect(),
		radius: style.borderRadius,
		background: style.background,
		shadow: style.boxShadow,
		page,
		pageRect: page?.getBoundingClientRect() ?? null,
	};
}

/** A lifeless copy of the page before, without its field and whatever was written into it. */
function fadeOut({ page, pageRect }: Departure): Animation[] {
	if (!page || !pageRect) return [];
	const picture = page.cloneNode(true) as HTMLElement;
	for (const element of picture.querySelectorAll("form")) element.remove();
	for (const element of [picture, ...picture.querySelectorAll("*")])
		for (const name of ["id", "role", "data-testid", "aria-live"])
			element.removeAttribute(name);
	picture.inert = true;
	picture.setAttribute("aria-hidden", "true");
	Object.assign(picture.style, {
		position: "fixed",
		// Above the list and below the search, which is the field on its way.
		zIndex: "calc(var(--z-index-search) - 1)",
		pointerEvents: "none",
		left: `${pageRect.left}px`,
		top: `${pageRect.top}px`,
		width: `${pageRect.width}px`,
		height: `${pageRect.height}px`,
	});
	document.body.append(picture);
	const gone = () => picture.remove();
	const fading = picture.animate([{ opacity: 1 }, { opacity: 0 }], {
		duration: FADE_MS,
		easing: "ease-in",
		fill: "forwards",
	});
	fading.finished.then(gone, gone);
	return [fading];
}

/** The place it has just left, if it was the other one. */
function takeDeparture(to: Place): Departure | null {
	const from = departure;
	departure = null;
	if (!from || from.from === to) return null;
	return performance.now() - from.at > STILL_ON_ITS_WAY_MS ? null : from;
}

function travel(field: HTMLElement, from: Departure): Animation[] {
	const before = fadeOut(from);
	const to = field.getBoundingClientRect();
	const style = getComputedStyle(field);
	const size = (rect: DOMRect) => ({
		width: `${rect.width}px`,
		minWidth: `${rect.width}px`,
		maxWidth: `${rect.width}px`,
		height: `${rect.height}px`,
	});
	const own = field.animate(
		[
			{
				...size(from.rect),
				transform: `translate(${from.rect.left - to.left}px, ${from.rect.top - to.top}px)`,
				marginBottom: `${to.height - from.rect.height}px`,
				borderRadius: from.radius,
				background: from.background,
				boxShadow: from.shadow,
			},
			{
				...size(to),
				transform: "none",
				marginBottom: "0px",
				borderRadius: style.borderRadius,
				background: style.background,
				boxShadow: style.boxShadow,
			},
		],
		{ duration: TRAVEL_MS, easing: EASE },
	);
	const insides = [...field.children].map((child) =>
		child.animate(
			[{ opacity: 0 }, { opacity: 0, offset: 0.35 }, { opacity: 1 }],
			{ duration: TRAVEL_MS },
		),
	);
	const others = [...document.querySelectorAll<HTMLElement>(ARRIVING)]
		.filter(
			(element) =>
				!element.contains(field) &&
				!element.closest("[aria-hidden=true][inert]") &&
				element.getBoundingClientRect().top < innerHeight,
		)
		.map((element, at) =>
			element.animate(
				[{ opacity: 0 }, { opacity: getComputedStyle(element).opacity }],
				{
					duration: 300,
					delay: 40 + Math.min(at, 20) * 14,
					easing: "ease-out",
					fill: "backwards",
				},
			),
		);
	return [own, ...insides, ...others, ...before];
}

export function useFieldTravel(
	place: Place,
	findField: () => HTMLElement | null | undefined,
	/** It has come from the other place. */
	onArrive?: () => void,
) {
	const find = useEffectEvent(findField);
	const arrived = useEffectEvent(() => onArrive?.());
	useLayoutEffect(() => {
		const field = find();
		if (!field) return;
		const from = takeDeparture(place);
		const running = from && !matches("calm") ? travel(field, from) : [];
		if (from) arrived();
		return () => {
			// React takes the element away only after this. While nothing has moved yet it only tries the
			// page out, as it does in development, and the field still comes from the other place.
			if (
				from &&
				running[0]?.playState === "running" &&
				!running[0].currentTime
			)
				departure = from;
			else leave(place, field);
			for (const animation of running) animation.cancel();
		};
	}, [place]);
}
