import { matches } from "../lib/media";

/*
 * A row grows into its card and shrinks back. The page takes its final shape at once; then each part
 * travels there from where it was: the neighbours, the surface, the picture and the name. Whoever is
 * faster stops the movement, and the next one starts from where everything was at that moment.
 */

const EASE = "cubic-bezier(0.22, 1, 0.36, 1)";
const OPEN_MS = 280;
const CLOSE_MS = 240;
/** How far outside the window something still counts as seen. */
const NEAR = 600;
/** What is only there while the card is open. */
const ENTERS = "[data-enters], [data-enters-each] > *";

interface Part {
	rect: DOMRect;
	fontSize: number;
	fontWeight: string;
	letterSpacing: number;
	color: string;
	textWidth: number;
}

interface Snapshot {
	/** Where everything was that may have to move. */
	places: Map<HTMLElement, DOMRect>;
	/** The row or the card, as it was. */
	boxes: Map<string, BoxSnapshot>;
}

interface BoxSnapshot {
	rect: DOMRect;
	corner: number;
	parts: Map<string, Part>;
	picture: HTMLElement;
	hadFocus: boolean;
	/** On the phone the card scrolls, not the page. */
	scrollTop: number;
}

const rowOf = (root: HTMLElement, id: string) =>
	root.querySelector<HTMLElement>(`[data-row="${CSS.escape(id)}"]`);
const boxOf = (row: HTMLElement) => row.firstElementChild as HTMLElement;
/** Above this lies the search. */
const highestOf = (row: HTMLElement) =>
	Number.parseFloat(getComputedStyle(row).scrollMarginTop) || 0;
const surfaceOf = (row: HTMLElement) =>
	row.querySelector<HTMLElement>(".card-surface");

export class CardMovement {
	private running: Animation[] = [];
	/** Where the row stood before it opened, and how far the page was scrolled then. */
	private home: { id: string; top: number; scrollY: number } | null = null;
	/** Looks after the open card, as long as there is one. */
	private watcher: ResizeObserver | null = null;
	/** How far the open card was scrolled before it showed something else. */
	private stood: number | null = null;

	constructor(private readonly root: () => HTMLElement | null) {}

	/** Right before React changes the page. */
	measure(ids: (string | null)[]): Snapshot {
		const places = new Map<HTMLElement, DOMRect>();
		const boxes = new Map<string, BoxSnapshot>();
		const root = this.root();
		if (!root) return { places, boxes };
		for (const element of root.querySelectorAll<HTMLElement>("[data-moves]")) {
			const rect = element.getBoundingClientRect();
			if (rect.bottom > -NEAR && rect.top < innerHeight + NEAR)
				places.set(element, rect);
		}
		for (const id of ids) {
			const row = id && rowOf(root, id);
			if (!row) continue;
			const box = boxOf(row);
			const isCard = box.hasAttribute("data-card");
			const rect = box.getBoundingClientRect();
			boxes.set(id, {
				rect,
				corner: isCard ? cornerOf(surfaceOf(row)) : cornerOf(headOf(row)),
				parts: partsOf(box),
				picture: pictureOf(row, box, rect),
				hadFocus: row.contains(document.activeElement),
				scrollTop: box.scrollTop,
			});
		}
		return { places, boxes };
	}

	/** Right after React has changed the page. */
	play(before: Snapshot, closedId: string | null, openedId: string | null) {
		const root = this.root();
		if (!root) return;
		this.stop();
		const closed = closedId ? rowOf(root, closedId) : null;
		const opened = openedId ? rowOf(root, openedId) : null;
		const wasClosed = closedId ? before.boxes.get(closedId) : undefined;
		const wasOpened = openedId ? before.boxes.get(openedId) : undefined;
		const isPhone = matches("phone");

		if (!isPhone) {
			if (opened && openedId)
				this.scrollToCard(opened, openedId, wasOpened?.rect.top);
			else if (closed && closedId) this.scrollHome(closed, closedId);
		}
		if (!matches("calm")) {
			const duration = opened ? OPEN_MS : CLOSE_MS;
			if (!isPhone) this.moveNeighbours(before.places, opened, duration);
			if (closed && wasClosed)
				this.shrink(root, closed, wasClosed, isPhone, opened !== null);
			if (opened) this.grow(root, opened, wasOpened, isPhone);
		}
		this.watch(opened);
		if (opened) focusIn(opened);
		else if (closed && (wasClosed?.hadFocus || !isFocusPlaced()))
			closed
				.querySelector<HTMLElement>("[data-row-hit]")
				?.focus({ preventScroll: true });
	}

	/** The open card shows something else, like its form, or what it showed first again. */
	turn(
		before: Snapshot,
		id: string,
		from: string | undefined,
		to: string | undefined,
	) {
		const root = this.root();
		const row = root && rowOf(root, id);
		const was = before.boxes.get(id);
		if (!root || !row || !was) return;
		this.stop();
		const card = boxOf(row);
		const isPhone = matches("phone");
		if (from === undefined) this.stood = isPhone ? was.scrollTop : scrollY;
		if (to === undefined && this.stood !== null) {
			if (isPhone) card.scrollTop = this.stood;
			else scrollTo({ top: this.stood, behavior: "instant" });
			this.stood = null;
		} else if (isPhone) card.scrollTop = 0;
		else this.fitIntoWindow(row, was.rect.top);

		if (!matches("calm")) {
			const surface = surfaceOf(row);
			if (!isPhone && surface) {
				this.moveNeighbours(before.places, row, OPEN_MS);
				this.leavePicture(root, was, 110);
				this.animate(
					surface,
					[
						{ inset: insetBetween(was.rect, card.getBoundingClientRect()) },
						{ inset: "0px" },
					],
					{ duration: OPEN_MS },
				);
				this.moveParts(card, was.parts, OPEN_MS);
			}
			for (const element of card.querySelectorAll(ENTERS))
				this.animate(element, [{ opacity: 0 }, { opacity: 1 }], {
					duration: 160,
					delay: 30,
					fill: "backwards",
				});
		}
		// Back to the button that led there.
		const opener = to === undefined && from && openerOf(row, from);
		if (opener) opener.focus({ preventScroll: true });
		else focusIn(row);
	}

	private animate(
		element: Element,
		frames: Keyframe[],
		options: KeyframeAnimationOptions,
	): Animation {
		const animation = element.animate(frames, { easing: EASE, ...options });
		this.running.push(animation);
		return animation;
	}

	private stop() {
		for (const animation of this.running) animation.cancel();
		this.running = [];
	}

	private scrollToCard(row: HTMLElement, id: string, cameFrom?: number) {
		const top = this.fitIntoWindow(row, cameFrom);
		this.home = { id, top: cameFrom ?? top, scrollY: scrollY };
	}

	/**
	 * A card grows while it is open: the Server answers, or somebody opens more of it. As long as its
	 * head is in sight, its end stays there too.
	 */
	private watch(row: HTMLElement | null) {
		this.watcher?.disconnect();
		if (!row || matches("phone") || typeof ResizeObserver === "undefined")
			return;
		const box = boxOf(row);
		let height = box.offsetHeight;
		this.watcher = new ResizeObserver(() => {
			const hasGrown = box.offsetHeight > height + 2;
			height = box.offsetHeight;
			if (!hasGrown || !box.isConnected) return;
			const { top, bottom } = box.getBoundingClientRect();
			if (bottom <= innerHeight || top <= highestOf(row)) return;
			const isUntouched = this.home?.scrollY === scrollY;
			this.fitIntoWindow(row, top);
			if (this.home && isUntouched) this.home.scrollY = scrollY;
		});
		this.watcher.observe(box);
	}

	/** The row stays under the pointer. Only a card that would not fit moves up. */
	private fitIntoWindow(row: HTMLElement, cameFrom?: number): number {
		const box = boxOf(row).getBoundingClientRect();
		const top = Math.max(
			highestOf(row),
			Math.min(cameFrom ?? box.top, innerHeight - box.height - 24),
		);
		scrollBy({ top: box.top - top, behavior: "instant" });
		return top;
	}

	private scrollHome(row: HTMLElement, id: string) {
		// Whoever has scrolled since then stays where they are.
		if (this.home?.id === id && scrollY === this.home.scrollY)
			scrollBy({
				top: row.getBoundingClientRect().top - this.home.top,
				behavior: "instant",
			});
		this.home = null;
	}

	private moveNeighbours(
		places: Map<HTMLElement, DOMRect>,
		except: HTMLElement | null,
		duration: number,
	) {
		for (const [element, from] of places) {
			if (element === except || !element.isConnected) continue;
			const to = element.getBoundingClientRect();
			if (element.hasAttribute("data-paper")) {
				if (
					Math.abs(from.height - to.height) > 1 ||
					Math.abs(from.top - to.top) > 1
				)
					this.animate(
						element,
						[{ inset: insetBetween(from, to) }, { inset: "0px" }],
						{ duration, pseudoElement: "::before" },
					);
				continue;
			}
			const x = from.left - to.left;
			const y = onPixel(from.top) - onPixel(to.top);
			const isSeen =
				Math.max(from.bottom, to.bottom) > 0 &&
				Math.min(from.top, to.top) < innerHeight;
			if (!isSeen || (Math.abs(x) < 1 && Math.abs(y) < 1)) continue;
			this.animate(
				element,
				[{ translate: `${x}px ${y}px` }, { translate: "0px 0px" }],
				{ duration },
			);
		}
	}

	private grow(
		root: HTMLElement,
		row: HTMLElement,
		from: BoxSnapshot | undefined,
		isPhone: boolean,
	) {
		const card = boxOf(row);
		const surface = surfaceOf(row);
		if (from && surface) {
			this.leavePicture(root, from, 110);
			if (isPhone)
				this.animate(
					card,
					[
						{
							clipPath: `inset(${from.rect.top}px ${innerWidth - from.rect.right}px ${innerHeight - from.rect.bottom}px ${from.rect.left}px round ${from.corner}px)`,
						},
						{ clipPath: "inset(0px round 0px)" },
					],
					{ duration: OPEN_MS },
				);
			else
				this.animate(
					surface,
					[
						{
							inset: insetBetween(from.rect, card.getBoundingClientRect()),
							borderRadius: `${from.corner}px`,
						},
						{ inset: "0px", borderRadius: `${cornerOf(surface)}px` },
					],
					{ duration: OPEN_MS },
				);
			this.animate(surface, [{ opacity: 0 }, { opacity: 1 }], {
				duration: 70,
				easing: "linear",
			});
			this.moveParts(card, from.parts, OPEN_MS);
		}
		card.querySelectorAll<HTMLElement>(ENTERS).forEach((element, index) => {
			this.animate(
				element,
				[
					{ opacity: 0, transform: "translateY(-6px)" },
					{ opacity: 1, transform: "none" },
				],
				{
					duration: 200,
					delay: 50 + index * 18,
					easing: "cubic-bezier(0.2, 0.6, 0.3, 1)",
					fill: "backwards",
				},
			);
		});
	}

	private shrink(
		root: HTMLElement,
		row: HTMLElement,
		from: BoxSnapshot,
		isPhone: boolean,
		isSwap: boolean,
	) {
		if (isPhone) {
			from.picture.dataset.whole = "";
			root.append(from.picture);
			from.picture.scrollTop = Number(from.picture.dataset.scrolled);
			const leaving = this.animate(
				from.picture,
				[
					{ opacity: 1, transform: "none" },
					{ opacity: 0, transform: "translateY(20px)" },
				],
				{ duration: 150, easing: "ease-in", fill: "forwards" },
			);
			leaving.onfinish = () => from.picture.remove();
			// Somebody opens the next card meanwhile.
			leaving.oncancel = () => from.picture.remove();
			return;
		}
		const surface = surfaceOf(row);
		const to = boxOf(row).getBoundingClientRect();
		if (!surface) return;
		this.leavePicture(root, from, isSwap ? 170 : 110, to);
		row.dataset.closing = "";
		const finish = () => {
			delete row.dataset.closing;
		};
		const shrinking = this.animate(
			surface,
			[
				{
					inset: insetBetween(from.rect, to),
					borderRadius: `${from.corner}px`,
				},
				{ inset: "0px", borderRadius: `${cornerOf(headOf(row))}px` },
			],
			{ duration: CLOSE_MS },
		);
		shrinking.onfinish = finish;
		shrinking.oncancel = finish;
		this.animate(surface, [{ opacity: 1 }, { opacity: 0 }], {
			duration: 130,
			delay: 110,
			easing: "ease-out",
			fill: "forwards",
		});
		this.moveParts(boxOf(row), from.parts, CLOSE_MS);
		for (const element of row.querySelectorAll("[data-returns]"))
			this.animate(element, [{ opacity: 0 }, {}], {
				duration: 160,
				delay: 80,
				fill: "backwards",
			});
	}

	/** What goes does not vanish at once: a picture of it stays where it was and fades. */
	private leavePicture(
		root: HTMLElement,
		{ picture, rect }: BoxSnapshot,
		duration: number,
		shrinksTo?: DOMRect,
	) {
		root.append(picture);
		if (shrinksTo)
			this.animate(
				picture,
				[
					{ clipPath: "inset(0px)" },
					{ clipPath: `inset(${insetBetween(shrinksTo, rect)})` },
				],
				{ duration: CLOSE_MS, fill: "forwards" },
			);
		const fading = this.animate(picture, [{ opacity: 1 }, { opacity: 0 }], {
			duration,
			easing: "ease-out",
			fill: "forwards",
		});
		fading.onfinish = () => picture.remove();
		fading.oncancel = () => picture.remove();
	}

	private moveParts(
		box: HTMLElement,
		from: Map<string, Part>,
		duration: number,
	) {
		const to = partsOf(box);
		for (const element of box.querySelectorAll<HTMLElement>("[data-travels]")) {
			const name = element.dataset.travels ?? "";
			const start = from.get(name);
			const end = to.get(name);
			if (!start?.rect.height || !end?.rect.height) continue;
			this.animate(element, partFrames(element, name, start, end), {
				duration,
				fill: "backwards",
			});
		}
	}
}

/** The name keeps the weight and the spacing it had and takes on the new ones on the way. */
function partFrames(
	element: HTMLElement,
	name: string,
	from: Part,
	to: Part,
): Keyframe[] {
	const isText = name === "title";
	const scale = isText
		? from.fontSize / to.fontSize
		: from.rect.height / to.rect.height;
	const y =
		from.rect.top +
		from.rect.height / 2 -
		to.rect.top -
		(to.rect.height * scale) / 2;
	const start: Keyframe = {
		transformOrigin: "0 0",
		transform: `translate(${from.rect.left - to.rect.left}px, ${y}px) scale(${scale})`,
	};
	const end: Keyframe = { transformOrigin: "0 0", transform: "none" };
	if (isText) {
		const letters = Math.max(1, element.textContent?.length ?? 1);
		element.style.fontWeight = from.fontWeight;
		const spacing =
			to.letterSpacing +
			(from.textWidth / scale - textWidth(element)) / letters;
		element.style.fontWeight = "";
		Object.assign(start, {
			fontWeight: from.fontWeight,
			letterSpacing: `${spacing}px`,
			color: from.color,
		});
		end.letterSpacing = `${to.letterSpacing}px`;
	}
	return [start, end];
}

function partsOf(box: HTMLElement): Map<string, Part> {
	const parts = new Map<string, Part>();
	for (const element of box.querySelectorAll<HTMLElement>("[data-travels]")) {
		const style = getComputedStyle(element);
		parts.set(element.dataset.travels ?? "", {
			rect: element.getBoundingClientRect(),
			fontSize: Number.parseFloat(style.fontSize),
			fontWeight: style.fontWeight,
			letterSpacing: Number.parseFloat(style.letterSpacing) || 0,
			color: style.color,
			textWidth: textWidth(element),
		});
	}
	return parts;
}

function textWidth(element: HTMLElement): number {
	const range = document.createRange();
	range.selectNodeContents(element);
	return range.getBoundingClientRect().width;
}

/** A lifeless copy that stands exactly where the original is. */
function pictureOf(
	row: HTMLElement,
	box: HTMLElement,
	rect: DOMRect,
): HTMLElement {
	const picture = box.cloneNode(true) as HTMLElement;
	picture.classList.add("card-ghost");
	picture.classList.toggle("bg-hover", row.matches(":hover:not([data-open])"));
	for (const element of [picture, ...picture.querySelectorAll("*")])
		for (const name of [
			"id",
			"data-card",
			"data-testid",
			"data-row-hit",
			"aria-live",
			"role",
		])
			element.removeAttribute(name);
	picture.inert = true;
	picture.setAttribute("aria-hidden", "true");
	picture.dataset.scrolled = String(box.scrollTop);
	const inks = getComputedStyle(row);
	for (const name of ["--color-ink", "--color-ink-soft", "--color-ink-quiet"])
		picture.style.setProperty(name, inks.getPropertyValue(name));
	Object.assign(picture.style, {
		left: `${rect.left}px`,
		top: `${rect.top}px`,
		width: `${rect.width}px`,
		height: `${rect.height}px`,
	});
	return picture;
}

const headOf = (row: HTMLElement) =>
	row.querySelector<HTMLElement>("[data-row-head]");

/** A movement begins and ends exactly like the state before and after it, so no number stands here. */
function cornerOf(element: HTMLElement | null): number {
	if (!element) return 0;
	const { width, height } = element.getBoundingClientRect();
	const radius = Number.parseFloat(getComputedStyle(element).borderRadius) || 0;
	return Math.min(radius, width / 2 || radius, height / 2 || radius);
}

const insetBetween = (inner: DOMRect, outer: DOMRect) =>
	`${inner.top - outer.top}px ${outer.right - inner.right}px ${outer.bottom - inner.bottom}px ${inner.left - outer.left}px`;

/** Writing stands on whole pixels before and after. */
const onPixel = (value: number) =>
	Math.round(value * devicePixelRatio) / devicePixelRatio;

/** The button of the card that shows something else in it. It says so with `data-opens`. */
const openerOf = (row: HTMLElement, view: string) =>
	row.querySelector<HTMLElement>(`[data-opens~="${CSS.escape(view)}"]`);

const isFocusPlaced = () =>
	document.activeElement !== null && document.activeElement !== document.body;

function focusIn(row: HTMLElement) {
	const target =
		row.querySelector<HTMLElement>("[data-first-focus]") ??
		row.querySelector<HTMLElement>("[data-card] button");
	target?.focus({ preventScroll: true });
}
