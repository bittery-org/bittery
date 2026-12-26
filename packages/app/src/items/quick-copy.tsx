import { m } from "@bittery/i18n/paraglide/messages";
import { CopySign, cn, useCopied, WithTip } from "@bittery/ui";
import { IconAtSign, IconCopy, IconPasskey } from "@bittery/ui/icons";
import { placeOf, useCopy, useNextStep } from "./copying";
import type { Item } from "./items-provider";
import { type Step, stepLabel, stepsOf } from "./steps";

/** Always the same two places: the @ is the user name, the key is the password. */
function quickSteps(item: Item): Step[] {
	const steps = stepsOf(item);
	if (item.category !== "login") return steps.slice(0, 1);
	const named = (name: Step["name"]) =>
		steps.filter((step) => step.name === name);
	return [...named("username"), ...named("password")];
}

/** The copy signs at the right end of a row. Nobody has to open an Item to sign in. */
export function QuickCopies({
	item,
	isBest = false,
	isRaised = false,
	className,
}: {
	item: Item;
	/** The first hit of a search has room for words. */
	isBest?: boolean;
	/** They look like buttons at once, where they only come with the pointer. */
	isRaised?: boolean;
	className?: string;
}) {
	const next = useNextStep(item.id);
	const steps = quickSteps(item);
	const code = stepsOf(item).find(({ name }) => name === "code");
	// After the password the code takes its place, for the third step of signing in.
	const shown =
		next === "code" && code && item.category === "login"
			? [...steps.slice(0, -1), code]
			: steps;
	return (
		<span
			data-returns
			className={cn(
				"absolute right-2 z-1 flex phone:static phone:col-start-3 phone:-mr-2",
				isRaised && "gap-1",
				className,
			)}
		>
			{shown.map((step, at) => (
				<QuickCopy
					// The code stands on the button of the password, so whoever has the focus there keeps it.
					key={steps[at]?.name ?? step.name}
					item={item}
					step={step}
					isNext={next === step.name}
					hasWord={isBest}
					isRaised={isRaised}
				/>
			))}
		</span>
	);
}

function QuickCopy({
	item,
	step,
	isNext,
	hasWord,
	isRaised,
}: {
	item: Item;
	step: Step;
	isNext: boolean;
	hasWord: boolean;
	isRaised: boolean;
}) {
	const { copyStep } = useCopy();
	const copied = useCopied(placeOf(item, step.name));
	const label = m.item_copy_step({ label: stepLabel(step.name) });
	const isCode = step.name === "code" && item.category === "login";
	return (
		<WithTip text={label} keys={step.keys} atOnce>
			<button
				type="button"
				aria-label={m.item_copy_step_of({ step: label, title: item.title })}
				onClick={() => void copyStep(item, step)}
				// Held down, Enter would go on with the next step.
				onKeyDown={(event) => event.repeat && event.preventDefault()}
				{...copied}
				className={cn(
					"group/copy flex h-tap w-8 items-center justify-center gap-1.5 rounded-full font-medium text-ink-quiet text-small transition-[color,background-color,box-shadow] phone:h-11 phone:w-11 phone:[&>span]:text-[1.125rem]",
					"[@media(hover:hover)]:text-ink-rest [@media(hover:hover)]:group-focus-within/row:text-ink-soft [@media(hover:hover)]:group-hover/row:text-ink-soft hover:bg-key-hover hover:text-ink hover:shadow-key phone:hover:bg-transparent phone:hover:shadow-none",
					isRaised &&
						"h-sign w-sign bg-key shadow-key [@media(hover:hover)]:text-ink-soft",
					isNext &&
						"bg-key text-brand! shadow-key finger phone:mx-1 phone:h-9 phone:w-9",
					isCode && "w-auto px-2.5 text-ink! phone:w-auto phone:px-3",
					hasWord &&
						"row-words:mr-1.5 row-words:w-23.5 row-words:bg-key row-words:text-ink! row-words:shadow-key",
					"data-copied:bg-done data-copied:text-on-done! phone:data-copied:bg-transparent phone:data-copied:text-ink!",
				)}
			>
				<CopySign sign={signOf(item, step)} />
				{isCode && <span>{m.item_step_code_short()}</span>}
				{hasWord && !isCode && (
					<span className="hidden row-words:inline">
						{shortLabel(step.name)}
					</span>
				)}
			</button>
		</WithTip>
	);
}

function signOf(item: Item, step: Step) {
	if (item.category !== "login" || step.name === "code") return <IconCopy />;
	return step.name === "username" ? <IconAtSign /> : <IconPasskey />;
}

const shortLabel = (name: Step["name"]) =>
	name === "username"
		? m.item_step_username_short()
		: name === "number"
			? m.item_step_number_short()
			: stepLabel(name);
