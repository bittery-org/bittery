import { useI18n } from "@bittery/i18n/react";
import {
	Button,
	CopyButton,
	cn,
	HiddenSecret,
	Secret,
	Shortcut,
	spokenShortcut,
} from "@bittery/ui";
import { IconPlus } from "@bittery/ui/icons";
import { useState } from "react";
import { PasswordHint } from "../security/password-hint";
import { CodeRing } from "./code-ring";
import { CopyClock } from "./copy-clock";
import { placeOf, useCopy, useNextStep } from "./copying";
import { showLabel } from "./item-values";
import type { Item } from "./items-provider";
import { useOneTimeCode } from "./one-time-code";
import { type Step, stepLabel, stepsOf } from "./steps";

/**
 * What a website asks for, below each other and in its order. The next step has the main button, and
 * the whole line copies, not only the button.
 */
export function SignInSteps({
	item,
	onAddPassword,
}: {
	item: Item;
	/** For a login without one. Nothing if this Vault is read-only. */
	onAddPassword?: () => void;
}) {
	const { m } = useI18n();
	const isAsked = item.ownVersion?.differs.includes("password") === true;
	// The question above shows both passwords.
	const steps = stepsOf(item).filter(
		({ name }) => !(isAsked && name === "password"),
	);
	const next = useNextStep(item.id);
	const first = steps.find(({ name }) => name === next) ?? steps[0];
	const needsPassword =
		item.category === "login" &&
		!item.password &&
		!isAsked &&
		onAddPassword !== undefined;
	return (
		<div className="-mx-inset overflow-hidden rounded-in bg-well shadow-well phone:mx-0">
			{steps.map((step) => (
				<StepLine
					key={step.name}
					item={item}
					step={step}
					// Which version counts is the first thing to say.
					isNext={!isAsked && step === first}
				/>
			))}
			{needsPassword && (
				<div className={line}>
					<span className={word}>{m.item_step_password()}</span>
					<span className="text-ink-soft phone:col-start-1">
						{m.item_no_password()}
					</span>
					<Button
						size="big"
						variant={steps.length === 0 ? "main" : "normal"}
						onClick={onAddPassword}
						className="phone:col-start-2 phone:row-span-2 phone:row-start-1"
					>
						<IconPlus />
						{m.item_add_password()}
					</Button>
				</div>
			)}
			<PasswordHint item={item} />
		</div>
	);
}

const line =
	"relative grid min-h-15 grid-cols-[var(--spacing-label)_minmax(0,1fr)_auto] items-center px-inset py-2 transition-colors before:absolute before:inset-x-inset before:top-0 before:h-px before:bg-line first:before:hidden hover:bg-ink/2.5 phone:min-h-17 phone:grid-cols-[minmax(0,1fr)_auto] phone:gap-x-2 phone:py-2.5 phone:pr-2.5 phone:pl-4 phone:before:right-0 phone:before:left-4";
const word =
	"grid text-ink-quiet text-small leading-4.5 phone:flex phone:gap-2 phone:self-end phone:leading-5";

function StepLine({
	item,
	step,
	isNext,
}: {
	item: Item;
	step: Step;
	isNext: boolean;
}) {
	const { m } = useI18n();
	const { copyStep } = useCopy();
	const place = placeOf(item, step.name);
	const label = stepLabel(step.name);
	const copy = () => void copyStep(item, step);
	const [isShown, setIsShown] = useState(false);
	const isHidden = step.isSecret && step.name !== "code";
	return (
		<div className={line} data-step={step.name}>
			<button
				type="button"
				tabIndex={-1}
				aria-hidden
				onClick={copy}
				className="absolute inset-0"
			/>
			<span className={word}>
				{label}
				<CopyClock place={place} />
			</span>
			<span className="pointer-events-none relative flex min-w-0 items-center gap-3.5 font-medium text-value [overflow-wrap:anywhere] phone:col-start-1 phone:row-start-2 phone:min-h-7 phone:text-lead">
				<StepValue item={item} step={step} isShown={isShown} />
			</span>
			<span className="relative flex items-center gap-1.5 phone:col-start-2 phone:row-span-2 phone:row-start-1 phone:gap-1">
				{isHidden && (
					<Button
						variant="quiet"
						size="big"
						aria-label={showLabel(label, isShown)}
						onClick={() => setIsShown(!isShown)}
						className="min-w-22 phone:min-w-0 phone:px-3 phone:text-ink phone:text-row"
					>
						{isShown ? m.ui_hide() : m.ui_show()}
					</Button>
				)}
				<StepCopy
					place={place}
					label={m.item_copy_step({ label })}
					keys={step.keys}
					isMain={isNext}
					onClick={copy}
				/>
			</span>
		</div>
	);
}

function StepCopy({
	place,
	label,
	keys,
	isMain,
	onClick,
}: {
	place: string;
	label: string;
	keys?: string;
	isMain: boolean;
	onClick: () => void;
}) {
	const { m } = useI18n();
	return (
		<CopyButton
			place={place}
			variant={isMain ? "main" : "normal"}
			size="big"
			aria-label={label}
			aria-keyshortcuts={keys && spokenShortcut(keys)}
			data-first-focus={isMain ? "" : undefined}
			onClick={onClick}
			end={
				keys && (
					<Shortcut
						keys={keys}
						className={cn(
							"phone:hidden",
							isMain && "bg-black/16 text-current shadow-none dark:bg-black/20",
						)}
					/>
				)
			}
			className="min-w-34 font-strong phone:min-w-0 phone:w-11 phone:px-0 phone:[&>span:nth-child(2)]:hidden phone:[&_svg]:size-4.5"
		>
			{m.item_copy()}
		</CopyButton>
	);
}

function StepValue({
	item,
	step,
	isShown,
}: {
	item: Item;
	step: Step;
	isShown: boolean;
}) {
	if (step.name === "code")
		return (
			<>
				<Code item={item} className="text-big" />
				<CodeRing period={item.totpPeriod} />
			</>
		);
	const value = step.value ?? "";
	if (step.name === "number")
		return isShown ? (
			<Secret>{value.replace(/(.{4})(?=.)/g, "$1 ")}</Secret>
		) : (
			<HiddenSecret size="big" end={value.slice(-4)} />
		);
	if (step.name === "expiry") return <span>{value.replace("/", " / ")}</span>;
	if (!step.isSecret) return <span>{value}</span>;
	if (isShown) return <Secret>{value}</Secret>;
	return step.name === "cvv" ? (
		<HiddenSecret length={value.length} />
	) : (
		<HiddenSecret size="big" />
	);
}

/** The code of this moment, in two halves. */
function Code({ item, className }: { item: Item; className: string }) {
	const { m } = useI18n();
	const code = useOneTimeCode(item);
	if (code === undefined) return null;
	if (code === null)
		return <span className="text-ink-soft">{m.item_code_broken()}</span>;
	return (
		<span
			className={cn(
				"flex gap-[0.3em] font-strong tabular-nums leading-[1.2] tracking-title",
				className,
			)}
		>
			<span>{code[0]}</span>
			<span>{code[1]}</span>
		</span>
	);
}

/** One thing alone in the well: a code, a note, an address. */
export function MainValue({ item }: { item: Item }) {
	const { m } = useI18n();
	const { copyStep } = useCopy();
	const [step] = stepsOf(item);
	if (!step) return null;
	const place = placeOf(item, step.name);
	const label = stepLabel(step.name);
	return (
		<div className="relative -mx-inset grid min-h-20 grid-cols-[minmax(0,1fr)_auto] items-center gap-x-4 overflow-hidden rounded-in bg-well py-3.5 pr-4 pl-inset shadow-well phone:mx-0 phone:grid-cols-1 phone:p-4">
			<div>
				<span className="flex items-center gap-2.5 text-ink-quiet text-tiny leading-4.5 phone:leading-5">
					{label}
					{step.name === "code" && (
						<CodeRing period={item.totpPeriod} className="text-tiny" />
					)}
					<CopyClock place={place} />
				</span>
				<div className="flex min-h-9 items-center gap-3.5 text-value">
					{step.name === "code" ? (
						<Code item={item} className="text-hero" />
					) : (
						<p className="whitespace-pre-line text-pretty leading-normal [overflow-wrap:anywhere]">
							{step.value}
						</p>
					)}
				</div>
			</div>
			<CopyButton
				place={place}
				variant="main"
				size="big"
				data-first-focus=""
				aria-label={m.item_copy_step({ label })}
				aria-keyshortcuts={spokenShortcut("⌘C")}
				onClick={() => void copyStep(item, step)}
				end={
					<Shortcut
						keys="⌘C"
						className="bg-black/16 text-current shadow-none phone:hidden dark:bg-black/20"
					/>
				}
				className="phone:mt-3.5 phone:h-12 phone:text-row"
			>
				{m.item_copy()}
			</CopyButton>
		</div>
	);
}
