import { Combobox } from "@base-ui/react/combobox";
import { useI18n } from "@bittery/i18n/react";
import {
	type KeyboardEvent,
	type ReactElement,
	type ReactNode,
	type RefObject,
	useRef,
	useState,
} from "react";
import {
	IconCheck,
	IconChevronDown,
	IconPlus,
	IconSearch,
	IconTag,
	IconX,
} from "../icons";
import { fits, plain } from "../lib/find";
import { matches } from "../lib/media";
import { cn, portalLayer } from "../lib/utils";
import { Button } from "./button";
import { FoundText } from "./found-text";
import { IconButton } from "./icon-button";
import { fieldLook } from "./input";
import { floatingPlace, floatingSurface } from "./menu";

export interface Choice {
	value: string;
	label: string;
	/** A `ColorSign`, a `TagDot` or an `Avatar`. */
	sign?: ReactNode;
	/** The sign is a whole picture, so the choice is a row with two lines. */
	isTall?: boolean;
	/** Quiet, below the label, where two can have the same one. Typing finds it too. */
	detail?: string;
	/** Quiet, at the right end. */
	note?: string;
	/** Leads here too, typed as a whole, like the short form of a Vault. */
	alias?: string;
}

interface ChooserProps {
	/** What is chosen: "Open a Vault". */
	title: string;
	/** In the search field: "Find a Vault". */
	ask: string;
	options: readonly Choice[];
	/** Stand on top, in this order: what was used last, or what is used often. */
	first?: readonly string[];
	firstLabel?: string;
	/** For something that is not there yet. */
	create?: {
		label: (name: string) => string;
		onCreate: (name: string) => void;
	};
	/** The button that opens it. Without one, `opened` does. */
	trigger?: ReactElement;
	/** In the left column it opens beside the button, everywhere else below. */
	side?: "bottom" | "right";
	/**
	 * It lies over all of what it belongs to, like a card on a website. There is nothing beside it to click on, so it
	 * has a title and an X. So little of it is in sight at a time that it always has its search.
	 */
	isOver?: boolean;
}

/** With so few, everything is in sight and there is nothing to type. */
const FEW = 8;

interface Group {
	label?: string;
	items: Choice[];
}

const foot =
	"-mx-1.5 mt-1.5 -mb-1.5 flex items-center gap-1 border-t py-2 pr-2 pl-4";

/** One of many: Vaults, tags or people. Type to find, arrows and Enter to choose. */
export function Chooser({
	value,
	onChoose,
	opened,
	more,
	...props
}: ChooserProps & {
	value: string | null;
	onChoose: (value: string) => void;
	/** A button below the list, for what is not chosen but made, like a new Vault. */
	more?: { label: string; onClick: () => void };
	/** For a menu that leads here: the list stands beside the button of the menu. */
	opened?: {
		isOpen: boolean;
		onChange: (isOpen: boolean) => void;
		at: RefObject<HTMLElement | null>;
	};
}) {
	const [isOpen, setIsOpen] = useState(false);
	const open = opened?.isOpen ?? isOpen;
	const setOpen = opened?.onChange ?? setIsOpen;
	const list = useChoices(props, []);
	return (
		<Combobox.Root
			{...list.root}
			open={open}
			onOpenChange={(next) => {
				setOpen(next);
				list.setQuery("");
			}}
			value={props.options.find((option) => option.value === value) ?? null}
			onValueChange={(option: Choice | null) =>
				option && onChoose(option.value)
			}
		>
			<ChooserLayer
				{...props}
				{...list}
				at={opened?.at}
				close={() => setOpen(false)}
				footer={
					more && (
						<div className={cn(foot, "justify-end")}>
							<Button
								className="phone:h-11 phone:text-row"
								onClick={() => {
									setOpen(false);
									more.onClick();
								}}
							>
								<IconPlus />
								{more.label}
							</Button>
						</div>
					)
				}
			/>
		</Combobox.Root>
	);
}

/** Several of many. What is chosen counts as soon as the list closes, however it closes. */
export function ManyChooser({
	values,
	onApply,
	applyLabel,
	createLabel,
	extra,
	startsOpen = false,
	...rest
}: Omit<ChooserProps, "create"> & {
	values: readonly string[];
	/** For a field that somebody has just added in order to choose something. */
	startsOpen?: boolean;
	/** With `createLabel` there can be values among them that were no option before. */
	onApply: (values: string[]) => void;
	applyLabel: string;
	/** Lets somebody add what is not there yet: "New tag “Garden”". */
	createLabel?: (name: string) => string;
	/** One more choice that holds for all of them. */
	extra?: ReactNode;
}) {
	const { m } = useI18n();
	const [draft, setDraft] = useState<string[] | null>(
		startsOpen ? [...values] : null,
	);
	const [added, setAdded] = useState<Choice[]>([]);
	const chosen = draft ?? values;
	const props = {
		...rest,
		options: [...rest.options, ...added],
		create: createLabel && {
			label: createLabel,
			onCreate: (name: string) => {
				setAdded([...added, { value: name, label: name, sign: <IconTag /> }]);
				setDraft([...chosen, name]);
				list.setQuery("");
			},
		},
	};
	const list = useChoices(props, [
		...added.map(({ value }) => value),
		...values,
	]);
	const setOpen = (open: boolean) => {
		list.setQuery("");
		setAdded([]);
		if (open) return setDraft([...values]);
		setDraft(null);
		const isSame =
			draft?.length === values.length &&
			draft.every((value, index) => value === values[index]);
		if (draft && !isSame) onApply(draft);
	};
	const found = list.query
		? list.root.filteredItems.flatMap(({ items }) => items)
		: [];
	const areAllChosen = found.every((option) => chosen.includes(option.value));
	return (
		<Combobox.Root
			{...list.root}
			multiple
			open={draft !== null}
			onOpenChange={setOpen}
			value={props.options.filter((option) => chosen.includes(option.value))}
			onValueChange={(options: Choice[]) =>
				setDraft(options.map((option) => option.value))
			}
		>
			<ChooserLayer
				{...props}
				{...list}
				isMany
				close={() => setOpen(false)}
				above={
					found.length > 1 && (
						<ListButton
							onClick={() => {
								const names = found.map((option) => option.value);
								const others = chosen.filter((name) => !names.includes(name));
								setDraft(areAllChosen ? others : [...others, ...names]);
							}}
						>
							{areAllChosen
								? m.ui_choose_none_of({ count: found.length })
								: m.ui_choose_all_of({ count: found.length })}
						</ListButton>
					)
				}
				footer={
					<>
						{extra && (
							<div className="border-t px-2.5 pt-2.5 pb-1 -mx-1.5 mt-1.5">
								{extra}
							</div>
						)}
						<div className={foot}>
							<span
								aria-live="polite"
								className="min-w-0 flex-1 truncate text-ink-soft text-small tabular-nums"
							>
								{chosen.length === 0
									? m.ui_chosen_none()
									: chosen.length < 3
										? props.options
												.filter((option) => chosen.includes(option.value))
												.map((option) => option.label)
												.join(", ")
										: m.ui_chosen_count({ count: chosen.length })}
							</span>
							<Button
								variant="quiet"
								onClick={() => setDraft([])}
								className={cn(chosen.length === 0 && "invisible")}
							>
								{m.ui_choose_none()}
							</Button>
							<Button variant="main" onClick={() => setOpen(false)}>
								{applyLabel}
							</Button>
						</div>
					</>
				}
			/>
		</Combobox.Root>
	);
}

/** Which options are shown, in which groups, while somebody types. */
function useChoices(
	{ options, first = [], firstLabel, create, isOver }: ChooserProps,
	chosenBefore: readonly string[],
) {
	const { m } = useI18n();
	const [query, setQuery] = useState("");
	const [isByKeys, setIsByKeys] = useState(false);
	const isTyped =
		options.length > FEW || create !== undefined || isOver === true;
	const groups = ((): Group[] => {
		const byValue = new Map(options.map((option) => [option.value, option]));
		const pick = (values: readonly string[]) =>
			values.flatMap((value) => byValue.get(value) ?? []);
		if (query.trim()) {
			const word = plain(query.trim());
			const named = options.filter(
				({ alias }) => alias && plain(alias) === word,
			);
			const found = options.filter(
				(option) =>
					named.includes(option) ||
					fits(option.label, query) ||
					fits(option.detail ?? "", query),
			);
			const top = [
				...named,
				...pick(first).filter(
					(option) => found.includes(option) && !named.includes(option),
				),
			];
			return [{ items: [...top, ...found.filter((o) => !top.includes(o))] }];
		}
		if (options.length <= FEW) return [{ items: [...options] }];
		const chosen = pick(chosenBefore);
		const top = pick(first).filter((option) => !chosen.includes(option));
		const rest = options.filter((o) => !top.includes(o) && !chosen.includes(o));
		if (chosen.length + top.length === 0) return [{ items: rest }];
		return [
			{ label: m.ui_choice_chosen(), items: chosen },
			{ label: firstLabel ?? m.ui_choice_recent(), items: top },
			{ label: m.ui_choice_all(), items: rest },
		].filter(({ items }) => items.length > 0);
	})();
	return {
		query,
		setQuery,
		isTyped,
		isByKeys,
		root: {
			onItemHighlighted: (_: unknown, { reason }: { reason: string }) =>
				setIsByKeys(reason === "keyboard"),
			items: [{ items: [...options] }] as Group[],
			filteredItems: groups,
			inputValue: query,
			onInputValueChange: (next: string, { reason }: { reason: string }) => {
				// Choosing something must not empty the search: more of it may be wanted.
				if (isTyped && (reason === "input-change" || reason === "input-clear"))
					setQuery(next);
			},
			itemToStringLabel: (option: Choice) => option.label,
			isItemEqualToValue: (a: Choice, b: Choice) => a.value === b.value,
			// The first one is chosen before anybody types, so Enter takes it. The types of `Combobox` leave
			// "always" out, though it shares this code with `Autocomplete`, which has it.
			autoHighlight: "always" as unknown as boolean,
		},
	};
}

function ChooserLayer({
	title,
	ask,
	options,
	create,
	trigger,
	side = "bottom",
	isOver = false,
	query,
	setQuery,
	isTyped,
	isByKeys,
	root,
	isMany = false,
	above,
	footer,
	at,
	close,
}: ChooserProps &
	ReturnType<typeof useChoices> & {
		at?: RefObject<HTMLElement | null>;
		isMany?: boolean;
		above?: ReactNode;
		footer?: ReactNode;
		close: () => void;
	}) {
	const { m } = useI18n();
	const popup = useRef<HTMLDivElement>(null);
	const name = query.trim();
	const isNothingFound = root.filteredItems.every(
		({ items }) => items.length === 0,
	);
	const canCreate =
		create !== undefined &&
		name !== "" &&
		!options.some((option) => plain(option.label) === plain(name));

	const createNew = () => {
		create?.onCreate(name);
		// More of them may be wanted.
		if (!isMany) close();
	};
	const onKeyDown = (
		event: KeyboardEvent & { preventBaseUIHandler?: () => void },
	) => {
		if (event.key !== "Enter") return;
		const isApply = isMany && (event.metaKey || event.ctrlKey);
		if (!isApply && !(isNothingFound && canCreate)) return;
		event.preventDefault();
		event.preventBaseUIHandler?.();
		if (isApply) close();
		else createNew();
	};

	return (
		<>
			{/* A combobox takes no name from its words, a button does. */}
			{trigger && <Combobox.Trigger role="button" render={trigger} />}
			<Combobox.Portal className={portalLayer}>
				<Combobox.Positioner
					anchor={at}
					// Before it has its place it must not lie below the page, or the focus scrolls there.
					positionMethod="fixed"
					align="start"
					side={side}
					// Where there is no room to the right it moves only as far as it has to.
					collisionAvoidance={{ side: "flip", align: "shift" }}
					collisionPadding={8}
					sideOffset={6}
					className={cn(
						isOver ? "!inset-0 !w-auto !transform-none" : floatingPlace,
						// The keyboard of a phone covers the lower half.
						"phone:h-[calc(74dvh-0.5rem)] phone:has-[input:not([readonly]):focus]:h-[calc(100dvh-1rem)]",
					)}
				>
					<Combobox.Popup
						ref={popup}
						data-layer
						data-keys={isByKeys || undefined}
						aria-label={title}
						// On the phone nobody wants the keyboard before they have seen the list.
						initialFocus={() => (matches("phone") ? popup.current : true)}
						finalFocus={at}
						className={cn(
							floatingSurface,
							"flex max-h-[min(30rem,var(--available-height))] w-[max(var(--spacing-chooser),var(--anchor-width))] flex-col p-1.5 phone:h-full phone:max-h-none phone:w-full",
							isOver &&
								"h-full max-h-none w-full rounded-none shadow-none [--color-ink-quiet:var(--color-ink-soft)] [--spacing-choice:2.5rem] [--text-tiny:var(--text-small)]",
						)}
					>
						{isOver && (
							<header className="flex items-center pt-1.5 pr-1 pb-2 pl-2.5">
								<h2 className="min-w-0 flex-1 truncate font-semibold text-lead leading-6 tracking-lead">
									{title}
								</h2>
								<IconButton label={m.ui_close()} onClick={close}>
									<IconX />
								</IconButton>
							</header>
						)}
						<p
							className={cn(
								"px-2.5 pt-1.5 pb-1.5 font-medium text-ink-quiet text-tiny phone:block phone:px-3.5 phone:pt-2 phone:pb-0.5 phone:leading-5",
								// A button that opens it says already what is chosen here.
								trigger && "hidden",
							)}
						>
							{title}
						</p>
						<div
							className={cn("relative mb-1 shrink-0", !isTyped && "sr-only")}
						>
							<IconSearch
								className={cn(
									"pointer-events-none absolute top-2.5 left-2.5 text-ink-quiet phone:top-3.5 phone:left-3.5",
									isOver && "top-3.5 left-3.5",
								)}
							/>
							<Combobox.Input
								aria-label={isTyped ? ask : title}
								placeholder={ask}
								readOnly={!isTyped}
								onKeyDown={onKeyDown}
								autoCapitalize="off"
								spellCheck={false}
								enterKeyHint="done"
								className={cn(
									fieldLook,
									"pl-8 phone:pl-10",
									isOver &&
										"h-wide rounded-full pl-10.5 text-value focus:shadow-search-on",
								)}
							/>
						</div>
						<div className="min-h-0 flex-1 overflow-y-auto [scrollbar-color:var(--color-line-strong)_transparent] [scrollbar-width:thin]">
							{above}
							<Combobox.List className="outline-none">
								{(group: Group) => (
									<Combobox.Group key={group.label ?? ""} items={group.items}>
										{group.label && (
											<Combobox.GroupLabel className="px-2.5 pt-2 pb-1 font-medium text-ink-quiet text-tiny phone:px-3.5">
												{group.label}
											</Combobox.GroupLabel>
										)}
										<Combobox.Collection>
											{(option: Choice) => (
												<Option
													key={option.value}
													option={option}
													query={query}
													isMany={isMany}
												/>
											)}
										</Combobox.Collection>
									</Combobox.Group>
								)}
							</Combobox.List>
							{isNothingFound && !canCreate && (
								<>
									<p
										role="status"
										className="px-2.5 py-3 text-ink-quiet text-small"
									>
										{m.ui_choice_nothing({ query: name })}
									</p>
									<ListButton onClick={() => setQuery("")}>
										{m.ui_choice_show_all()}
									</ListButton>
								</>
							)}
							{canCreate && (
								<ListButton onClick={createNew}>
									<IconPlus />
									{create.label(name)}
								</ListButton>
							)}
						</div>
						{footer}
					</Combobox.Popup>
				</Combobox.Positioner>
			</Combobox.Portal>
		</>
	);
}

const line =
	"flex min-h-choice w-full items-center gap-choice-edge rounded-in px-choice-edge py-1.5 text-left font-quiet text-button leading-5 phone:min-h-12 phone:px-3.5 phone:text-row";

function Option({
	option,
	query,
	isMany,
}: {
	option: Choice;
	query: string;
	isMany: boolean;
}) {
	return (
		<Combobox.Item
			value={option}
			className={cn(
				line,
				"group/option cursor-pointer select-none outline-none data-highlighted:bg-quiet-strong in-data-keys:data-highlighted:shadow-ring",
				option.isTall &&
					"min-h-row gap-mid py-0 font-medium text-value [--text-tiny:var(--text-row)]",
			)}
		>
			{option.sign}
			<span
				className={cn("min-w-0 flex-1 text-pretty", query && "text-ink-soft")}
			>
				<FoundText query={query}>{option.label}</FoundText>
				{option.detail && (
					<span className="block text-ink-quiet text-tiny leading-4 [overflow-wrap:anywhere] group-data-highlighted/option:text-ink-soft">
						<FoundText query={query}>{option.detail}</FoundText>
					</span>
				)}
			</span>
			{option.note && (
				<span className="shrink-0 text-ink-quiet text-tiny group-data-highlighted/option:text-ink-soft">
					{option.note}
				</span>
			)}
			{isMany ? (
				<span className="grid size-4.25 shrink-0 place-items-center rounded-mark shadow-[inset_0_0_0_1.5px_var(--color-ink-quiet)] group-data-selected/option:bg-main group-data-selected/option:shadow-none">
					<Combobox.ItemIndicator>
						<IconCheck className="size-3 stroke-3 text-on-main" />
					</Combobox.ItemIndicator>
				</span>
			) : (
				<Combobox.ItemIndicator>
					<IconCheck className="text-ink-soft" />
				</Combobox.ItemIndicator>
			)}
		</Combobox.Item>
	);
}

function ListButton({
	onClick,
	children,
}: {
	onClick: () => void;
	children: ReactNode;
}) {
	return (
		<button
			type="button"
			onClick={onClick}
			className={cn(
				line,
				"font-medium text-brand outline-none focus-visible:shadow-ring hover:bg-quiet-strong",
			)}
		>
			{children}
		</button>
	);
}

/** The trigger of a `Chooser` in a form: it looks like a field and says with its arrow that it opens. */
export function ChosenField({
	label,
	choice,
	placeholder,
	...props
}: React.ComponentProps<"button"> & {
	/** What is chosen here, for a screen reader: "Vault". */
	label: string;
	choice: Choice | undefined;
	placeholder?: string;
}) {
	return (
		<button
			type="button"
			aria-label={choice ? `${label}: ${choice.label}` : label}
			className={cn(
				fieldLook,
				"flex items-center gap-2 text-left aria-expanded:shadow-ring",
			)}
			{...props}
		>
			{choice?.sign}
			<span
				className={cn("min-w-0 flex-1 truncate", !choice && "text-ink-quiet")}
			>
				{choice?.label ?? placeholder}
			</span>
			{choice?.note && (
				<small className="text-ink-quiet text-small">{choice.note}</small>
			)}
			<IconChevronDown className="text-ink-quiet" />
		</button>
	);
}

const SHOWN_CHIPS = 6;

/** One of several things in a field. A click takes it out again. */
export function RemovableMark({
	removeLabel,
	onRemove,
	children,
}: {
	removeLabel: string;
	onRemove: () => void;
	children: ReactNode;
}) {
	return (
		<button
			type="button"
			aria-label={removeLabel}
			onClick={onRemove}
			className="finger inline-flex h-7 max-w-full items-center gap-1.5 rounded-full bg-quiet pr-1.5 pl-2.5 text-small transition-colors hover:bg-quiet-strong phone:h-9"
		>
			{typeof children === "string" ? (
				<span className="truncate">{children}</span>
			) : (
				children
			)}
			<IconX className="size-3 text-ink-quiet" />
		</button>
	);
}

/** Several chosen things in a form. Each can be taken back, and the last button adds more. */
export function ChosenManyField({
	choices,
	onRemove,
	removeLabel,
	addButton,
}: {
	choices: readonly Choice[];
	onRemove: (value: string) => void;
	removeLabel: (choice: Choice) => string;
	/** A `ManyChooser`. Its trigger gets the words for what does not fit: "and 12 more". */
	addButton: (more: number) => ReactNode;
}) {
	const shown = choices.length > FEW ? choices.slice(0, SHOWN_CHIPS) : choices;
	return (
		<div className="flex min-h-9 w-full flex-wrap items-center gap-1 rounded-in bg-well p-1.5 shadow-well phone:min-h-11">
			{shown.map((choice) => (
				<RemovableMark
					key={choice.value}
					removeLabel={removeLabel(choice)}
					onRemove={() => onRemove(choice.value)}
				>
					{choice.sign}
					<span className="truncate">{choice.label}</span>
				</RemovableMark>
			))}
			{addButton(choices.length - shown.length)}
		</div>
	);
}
