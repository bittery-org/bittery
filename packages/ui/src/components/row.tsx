import { useI18n } from "@bittery/i18n/react";
import type { ReactNode } from "react";
import { IconChevronLeft, IconX } from "../icons";
import { cn } from "../lib/utils";
import { Button } from "./button";
import { IconButton } from "./icon-button";
import type { RowPlace } from "./long-paper";

interface RowProps extends RowPlace {
	id: string;
	/** A `Tile`, an `Avatar` or a `ColorSign`. */
	picture?: ReactNode;
	title: ReactNode;
	/** The whole name for the tip, because a long one is cut. */
	titleText?: string;
	/** Small signs behind the name. */
	marks?: ReactNode;
	/** Whose it is. On the phone it stands below the name. */
	detail?: ReactNode;
	/** Where it lies. The phone has no room for it. */
	place?: ReactNode;
	/** The widths of picture, name, detail and place. */
	columns?: string;
	/**
	 * `tall` has the detail below the name at every width, for what says more than one word about itself.
	 * `person` is the same, larger, for the one whose page it is.
	 */
	look?: keyof typeof looks;
	/** What can be done without opening the row, at its right end. */
	actions?: ReactNode;
	/** With words on several buttons the phone has no room beside a `tall` one, so they stand below. */
	hasWideActions?: boolean;
	/** Beside the first row of a letter, if the letters have no headings of their own. */
	letter?: string;
	/** The hit of a search that Enter opens. */
	isSelected?: boolean;
	/** Without it the row only shows something. */
	onOpen?: () => void;
	/** The row is open and shows this. */
	card?: RowCard | null;
	testId?: string;
	className?: string;
}

export interface RowCard {
	/** Below the name: what kind of thing it is and where it lies. */
	under?: ReactNode;
	/** Signs at the right end of the head, in front of the X. */
	tools?: ReactNode;
	content: ReactNode;
	onClose: () => void;
	/** Beside the arrow on the phone, if it is not "Back". */
	backWord?: string;
	testId?: string;
}

const DEFAULT_COLUMNS =
	"grid-cols-[var(--spacing-tile)_minmax(0,1fr)_minmax(0,1.12fr)_auto]";

const twoLines =
	"grid-cols-[var(--spacing-tile)_minmax(0,1fr)_auto] gap-x-mid phone:grid-rows-[auto_auto] phone:items-start phone:gap-y-0.5 phone:py-3";

const looks = {
	line: { row: "phone:data-open:h-row", head: "h-row gap-x-mid" },
	tall: {
		row: "[--spacing-tile:2.25rem] phone:data-open:h-17",
		head: cn(twoLines, "h-15 phone:h-auto phone:min-h-17"),
	},
	person: {
		row: "[--spacing-tile:3.5rem] phone:data-open:h-22 phone:[--spacing-tile:4rem]",
		head: cn(twoLines, "h-22 gap-x-4 phone:h-auto phone:min-h-22"),
	},
};

/** The hits of a search are a grid, because a row has several things to press. The field names the marked one. */
export const hitId = (id: string) => `hit-${encodeURIComponent(id)}`;

/** A line of the paper. An Item, a person, a setting: all of them have the same axes, and all open here. */
export function Row({
	id,
	picture,
	title,
	titleText,
	marks,
	detail,
	place,
	columns = DEFAULT_COLUMNS,
	look = "line",
	actions,
	hasWideActions = false,
	letter,
	isSelected,
	onOpen,
	card,
	testId,
	className,
	...rowPlace
}: RowProps) {
	const Title = onOpen ? "button" : "span";
	const isTwoLines = look !== "line" && !card;
	const isHit = isSelected !== undefined;
	return (
		<li
			data-row={id}
			data-moves
			data-open={card ? "" : undefined}
			data-selected={isSelected || undefined}
			data-entry={isHit ? "" : undefined}
			{...(isHit && {
				id: hitId(id),
				role: "row",
				"aria-selected": isSelected,
			})}
			data-testid={testId}
			data-item-id={id}
			{...rowPlace}
			className={cn(
				"group/row relative scroll-mt-[calc(var(--below-frame)+var(--card-top,0.75rem))] text-ink",
				looks[look].row,
				// The line begins below the name, not below the picture, and leaves with the row it touches.
				"before:absolute before:top-0 before:right-inset before:left-[calc(var(--spacing-inset)+var(--spacing-tile)+var(--spacing-mid))] before:h-px before:bg-line before:transition-opacity first:before:hidden hover:before:opacity-0 data-open:before:opacity-0 data-selected:before:opacity-0 [li:is(:hover,[data-open],[data-selected])+&]:before:opacity-0",
				!card && "steps-back",
				className,
			)}
		>
			<div
				data-card={card ? "" : undefined}
				role={isHit ? "gridcell" : undefined}
				data-testid={card?.testId}
				className={cn(
					"relative",
					card &&
						"z-6 -mx-(--card-overhang) my-1.5 px-(--card-overhang) [--sheet-inset:calc(var(--card-overhang)+var(--spacing-inset))] phone:fixed phone:inset-0 phone:bottom-(--keyboard,0px) phone:flex phone:flex-col phone:[--sheet-inset:1.25rem] phone:z-card phone:m-0 phone:overflow-y-auto phone:overscroll-contain phone:bg-sheet phone:px-5 phone:pb-8 phone:has-[[data-slot=dialog-footer]]:pb-0 phone:[&_[data-slot=dialog-footer]]:mb-3",
				)}
			>
				<div className="card-surface" />
				{letter && (
					<span
						aria-hidden
						className="absolute top-0 -left-6 hidden h-row w-5 place-items-center font-medium text-ink-quiet text-mark columns:grid group-data-open/row:invisible"
					>
						{letter}
					</span>
				)}
				<div
					data-row-head
					className={cn(
						"relative grid items-center rounded-in",
						card
							? "h-20 grid-cols-[2.5rem_minmax(0,1fr)_auto] gap-3.5 px-inset phone:mb-5 phone:h-auto phone:grid-cols-[3rem_minmax(0,1fr)] phone:gap-y-3 phone:p-0"
							: cn(
									"px-inset transition-colors hover:bg-hover group-data-selected/row:bg-transparent",
									look === "line" && columns,
									looks[look].head,
									"phone:grid-cols-[var(--spacing-tile)_minmax(0,1fr)_auto]",
								),
					)}
				>
					{picture && (
						<span
							data-travels="picture"
							className={cn(
								"pointer-events-none grid",
								look === "line" && "loses-color",
								isTwoLines && "col-start-1 row-start-1 phone:row-span-2",
								card &&
									"[--spacing-tile:2.5rem] *:text-lead phone:row-start-2 phone:[--spacing-tile:3rem] phone:*:text-big",
							)}
						>
							{picture}
						</span>
					)}
					<div
						className={cn(
							"min-w-0",
							card
								? "phone:row-start-2"
								: "phone:col-start-2 phone:row-start-1",
							isTwoLines
								? "col-start-2 row-start-1 mb-5 phone:mb-0"
								: !card && detail && "phone:mt-2 phone:self-start",
						)}
					>
						<h3
							className={cn(
								"flex min-w-0 items-center gap-1.5 font-medium leading-5 phone:leading-5.5",
								card &&
									"font-semibold text-title leading-7 tracking-title phone:leading-7",
							)}
						>
							<Title
								{...(onOpen && {
									type: "button" as const,
									onClick: onOpen,
									"aria-expanded": Boolean(card),
									"data-row-hit": "",
								})}
								title={titleText}
								data-travels="title"
								className={cn(
									"min-w-0 truncate text-left",
									!card && "outline-none",
									onOpen &&
										!card &&
										"after:absolute after:inset-0 after:rounded-in focus-visible:after:shadow-ring",
									card && "pointer-events-none",
								)}
							>
								{title}
							</Title>
							{!card && marks}
						</h3>
						{card?.under && (
							<div
								data-enters
								className="flex flex-wrap items-center gap-x-3 text-ink-quiet text-small leading-5"
							>
								{card.under}
							</div>
						)}
					</div>
					{card ? (
						<CardTools onClose={card.onClose} backWord={card.backWord}>
							{card.tools}
						</CardTools>
					) : (
						<>
							{detail && (
								<span
									data-returns
									className={cn(
										"pointer-events-none min-w-0 text-small",
										isTwoLines && (look === "person" ? "mt-7" : "mt-5"),
										isTwoLines
											? "col-start-2 row-start-1 truncate text-ink-quiet leading-5 phone:row-start-2 phone:mt-0 phone:whitespace-normal"
											: "truncate text-ink-soft phone:col-start-2 phone:row-start-1 phone:mb-2 phone:self-end phone:leading-4.5",
									)}
								>
									{detail}
								</span>
							)}
							{place && (
								<span
									data-returns
									className="pointer-events-none flex min-w-0 items-center gap-2 text-ink-quiet text-small phone:hidden"
								>
									{place}
								</span>
							)}
							{isTwoLines ? (
								<span
									className={cn(
										"pointer-events-none col-start-3 row-start-1 flex items-center gap-1.5 text-ink-quiet text-small",
										hasWideActions
											? "phone:col-span-2 phone:col-start-2 phone:row-start-3 phone:-ml-3 phone:h-11 phone:*:grow"
											: "phone:row-span-2 phone:self-center",
									)}
								>
									{actions}
								</span>
							) : (
								actions
							)}
						</>
					)}
				</div>
				{card && (
					<div
						data-enters-each
						className="px-inset pb-5 has-[[data-slot=dialog-footer]]:pb-0 phone:flex phone:flex-1 phone:flex-col phone:px-0"
					>
						{card.content}
					</div>
				)}
			</div>
		</li>
	);
}

/** One sign to close: the X at the right on a computer, the arrow at the left on a phone. Never both. */
function CardTools({
	onClose,
	backWord,
	children,
}: {
	onClose: () => void;
	backWord?: string;
	children: ReactNode;
}) {
	const { m } = useI18n();
	return (
		<div
			data-enters
			className="-mr-2 flex items-center gap-0.5 phone:col-span-full phone:row-start-1 phone:-mx-2.5 phone:h-14 phone:[--spacing-sign:2.5rem] phone:[--spacing-tap:2.5rem] phone:[&_.lucide]:size-4.5 phone:[&_button]:text-ink"
		>
			<Button
				variant="quiet"
				onClick={onClose}
				className="mr-auto hidden pr-2.5 pl-1 font-quiet text-ink-soft! text-row phone:inline-flex"
			>
				<IconChevronLeft />
				{backWord ?? m.ui_back()}
			</Button>
			{children}
			<IconButton
				label={m.ui_close()}
				onClick={onClose}
				className="phone:hidden"
			>
				<IconX />
			</IconButton>
		</div>
	);
}
