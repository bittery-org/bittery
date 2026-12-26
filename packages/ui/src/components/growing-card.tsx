import {
	Component,
	type FocusEvent,
	type KeyboardEvent,
	type ReactNode,
	useEffect,
	useEffectEvent,
	useRef,
	useState,
} from "react";
import { isLayerOpen, useEscape } from "../lib/escape";
import { matches } from "../lib/media";
import { CardMovement } from "./growing-card-movement";

interface CardListProps {
	/** The row that is open as a card. There is only ever one. */
	openId: string | null;
	/** What the open card shows, if that is not what it shows first: its form, for example. */
	view?: string;
	/** X, Escape and a click beside the card. */
	onClose: () => void;
	/** Arrow up on the first row. The search lies there. */
	onLeaveTop?: () => void;
	children: ReactNode;
	className?: string;
}

/**
 * Holds rows that open where they stand. It moves everything between two states, closes the card and
 * leads the arrow keys from row to row. What is open belongs to whoever uses it.
 */
export function CardList({
	openId,
	view,
	onClose,
	onLeaveTop,
	children,
	className,
}: CardListProps) {
	const root = useRef<HTMLDivElement>(null);
	const [movement] = useState(() => new CardMovement(() => root.current));
	useEscape(openId !== null, onClose);
	useClickBeside(openId !== null, onClose);

	/** The row with the focus, and the ones that get it if it goes, for example into the trash. */
	const focused = useRef<{ row: Element; beside: string[] } | null>(null);
	const noteFocus = ({ target }: FocusEvent) => {
		const row = target.closest("[data-row]");
		const rows = [
			...(root.current?.querySelectorAll<HTMLElement>("[data-row]") ?? []),
		];
		const at = rows.indexOf(row as HTMLElement);
		focused.current = row && {
			row,
			beside: [rows[at + 1], rows[at - 1]].flatMap(
				(each) => each?.dataset.row ?? [],
			),
		};
	};
	useEffect(() => {
		if (!focused.current || focused.current.row.isConnected) return;
		const { beside } = focused.current;
		focused.current = null;
		if (document.activeElement !== document.body) return;
		const [next] = beside.flatMap(
			(id) =>
				root.current?.querySelector<HTMLElement>(
					`[data-row="${CSS.escape(id)}"] [data-row-hit]`,
				) ?? [],
		);
		(next ?? root.current?.closest("main"))?.focus({ preventScroll: true });
	});

	const moveFocus = (event: KeyboardEvent) => {
		if (event.key !== "ArrowDown" && event.key !== "ArrowUp") return;
		const hits = [
			...(root.current?.querySelectorAll<HTMLElement>("[data-row-hit]") ?? []),
		];
		const at = hits.indexOf(event.target as HTMLElement);
		if (at < 0) return;
		event.preventDefault();
		const next = hits[at + (event.key === "ArrowDown" ? 1 : -1)];
		if (next) next.focus();
		else if (event.key === "ArrowUp") onLeaveTop?.();
	};

	return (
		<MeasuredChange movement={movement} openId={openId} view={view}>
			{/* biome-ignore lint/a11y/noStaticElementInteractions: the keys belong to the rows inside */}
			<div
				ref={root}
				onKeyDown={moveFocus}
				onFocus={noteFocus}
				className={className}
			>
				{children}
			</div>
		</MeasuredChange>
	);
}

/** A class, because only `getSnapshotBeforeUpdate` sees the page before React changes it. */
class MeasuredChange extends Component<
	Shown & {
		movement: CardMovement;
		children: ReactNode;
	}
> {
	override getSnapshotBeforeUpdate({ openId, view }: Shown) {
		return openId === this.props.openId && view === this.props.view
			? null
			: this.props.movement.measure([openId, this.props.openId]);
	}
	override componentDidUpdate(
		{ openId, view }: Shown,
		_: unknown,
		before: ReturnType<CardMovement["measure"]> | null,
	) {
		if (!before) return;
		const { movement, openId: nowOpenId, view: nowView } = this.props;
		if (openId !== nowOpenId) movement.play(before, openId, nowOpenId);
		else if (openId) movement.turn(before, openId, view, nowView);
	}
	override render() {
		return this.props.children;
	}
}

type Shown = Pick<CardListProps, "openId" | "view">;

/** What a click does something with already. It does not close the card on top of that. */
const ACTS =
	"[data-card], [data-layer], [data-row], a, button, input, textarea, label";

function useClickBeside(isOpen: boolean, onClose: () => void) {
	const close = useEffectEvent(onClose);
	useEffect(() => {
		if (!isOpen) return;
		let startedBeside = false;
		const onPointerDown = (event: PointerEvent) => {
			startedBeside =
				!isLayerOpen() && !(event.target as Element).closest(ACTS);
		};
		const onClick = (event: MouseEvent) => {
			if (
				startedBeside &&
				!matches("phone") &&
				!(event.target as Element).closest(ACTS) &&
				// Somebody marks text and lets go beside the card.
				getSelection()?.isCollapsed !== false
			)
				close();
		};
		document.addEventListener("pointerdown", onPointerDown, true);
		document.addEventListener("click", onClick);
		return () => {
			document.removeEventListener("pointerdown", onPointerDown, true);
			document.removeEventListener("click", onClick);
		};
	}, [isOpen]);
}
