import type {
	NewPassword,
	PasswordRecipe,
} from "@bittery/client-runtime/client";
import { errorText, isCancelled } from "@bittery/client-runtime/presentation";
import { useRuntimeClient } from "@bittery/client-runtime/react";
import { getLocale } from "@bittery/i18n/paraglide/runtime";
import { useI18n } from "@bittery/i18n/react";
import { ratePassword } from "@bittery/shared/password-analysis";
import {
	Button,
	cn,
	Field,
	IconButton,
	SecretInput,
	Segmented,
	Slider,
	Switch,
	toast,
} from "@bittery/ui";
import { IconCheck, IconRefresh } from "@bittery/ui/icons";
import { type ReactNode, useId, useRef, useState } from "react";
import { useText } from "./lines";
import { useEntry } from "./use-entry-form";

type Kind = PasswordRecipe["type"];
type Recipes = { [Each in Kind]: Extract<PasswordRecipe, { type: Each }> };

/** A password: written, pasted or made. What is new is judged, and the generator opens below its field. */
export function PasswordLine() {
	const { m } = useI18n();
	const runtime = useRuntimeClient();
	const { isNew, start } = useEntry();
	const text = useText("password");
	const { value, onValueChange: write } = text;
	const input = useRef<HTMLInputElement>(null);
	/** Set as long as the password is one that Bittery has made. */
	const [made, setMade] = useState<NewPassword | null>(null);
	const recipe = made?.recipe;
	const [recipes, setRecipes] = useState(
		(): Recipes => ({
			characters: {
				type: "characters",
				length: 16,
				digits: true,
				symbols: true,
			},
			words: { type: "words", count: 4, language: getLocale() },
		}),
	);
	const [isAdjusting, setIsAdjusting] = useState(false);
	/** Whoever drags the slider asks faster than Core answers. Only the last answer counts. */
	const asked = useRef(0);
	const isChanged = value !== start.text.password;

	const make = async (next: PasswordRecipe = recipes.characters) => {
		setRecipes((now) => ({ ...now, [next.type]: next }));
		const request = ++asked.current;
		try {
			const answer = await runtime.makePassword(next);
			if (request !== asked.current) return;
			setMade(answer);
			write(answer.password);
		} catch (error) {
			if (!isCancelled(error)) toast.error(errorText(error));
		}
	};
	const forgetMade = () => {
		asked.current++;
		setMade(null);
		setIsAdjusting(false);
	};
	const writeOwn = () => {
		forgetMade();
		write("");
		input.current?.focus();
	};

	return (
		<>
			<Field
				label={m.item_step_password()}
				hint={
					(isNew || (value !== "" && isChanged)) && (
						<Links className={cn(value !== "" && "pb-1")}>
							{value !== "" && (
								<Quality
									password={value}
									made={made}
									hasLength={!isAdjusting && made !== null}
								/>
							)}
							{recipe && !isAdjusting && (
								<QuietLink onClick={() => setIsAdjusting(true)}>
									{m.form_password_adjust()}
								</QuietLink>
							)}
							{isNew &&
								(recipe ? (
									<QuietLink onClick={writeOwn}>
										{m.form_password_own()}
									</QuietLink>
								) : (
									<QuietLink
										onClick={() => void make()}
										data-testid="make-password"
									>
										{value
											? m.form_password_rather_make()
											: m.form_password_make()}
									</QuietLink>
								))}
						</Links>
					)
				}
			>
				<SecretInput
					{...text}
					ref={input}
					isOpen={isNew || made !== null}
					placeholder={isNew ? m.form_password_ask() : undefined}
					onValueChange={(next) => {
						forgetMade();
						write(next);
					}}
					// Whoever goes into a password that Bittery has made wants another one.
					onFocus={(event) => recipe && event.currentTarget.select()}
				>
					{isNew && recipe && (
						<IconButton
							autoFocus
							label={m.form_password_another()}
							onClick={() => void make(recipe)}
							className="text-ink-quiet"
						>
							<IconRefresh />
						</IconButton>
					)}
				</SecretInput>
				{!isNew && (
					<Button
						onClick={() => void make(recipe)}
						data-testid="make-password"
						className="min-w-22 phone:h-11"
					>
						{recipe && <IconRefresh />}
						{recipe ? m.form_password_new() : m.form_password_generate()}
					</Button>
				)}
			</Field>
			{recipe && isAdjusting && (
				<RecipeBox
					recipe={recipes[recipe.type]}
					onChange={(next) => void make(next)}
					onKind={(kind) => void make(recipes[kind])}
				/>
			)}
		</>
	);
}

const looks: Record<NewPassword["strength"], string> = {
	weak: "text-danger-ink",
	fair: "text-ink-quiet",
	strong: "text-good",
};

function Quality({
	password,
	made,
	hasLength,
}: {
	password: string;
	/** How strong it is follows from how it was made. */
	made: NewPassword | null;
	hasLength: boolean;
}) {
	const { m } = useI18n();
	const quality = made?.strength ?? ratePassword(password);
	const word = {
		strong: m.form_password_strong,
		fair:
			made?.recipe.type === "words"
				? m.form_password_fair_words
				: m.form_password_fair,
		weak: m.form_password_weak,
	}[quality]();
	return (
		<span className={cn("inline-flex items-center gap-1.5", looks[quality])}>
			{quality === "strong" && <IconCheck className="size-3.5 stroke-[2.25]" />}
			{word}
			{hasLength && (
				<span className="ml-0.5 phone:hidden">
					{m.form_password_length_of({ count: password.length })}
				</span>
			)}
		</span>
	);
}

/** How the next password is made. Every change makes one at once. */
function RecipeBox({
	recipe,
	onChange,
	onKind,
}: {
	recipe: PasswordRecipe;
	onChange: (recipe: PasswordRecipe) => void;
	onKind: (kind: Kind) => void;
}) {
	const { m } = useI18n();
	const size =
		recipe.type === "words"
			? {
					min: 3,
					max: 8,
					value: recipe.count,
					word: m.form_password_words_of({ count: recipe.count }),
					change: (count: number) => onChange({ ...recipe, count }),
				}
			: {
					min: 8,
					max: 40,
					value: recipe.length,
					word: m.form_password_length_of({ count: recipe.length }),
					change: (length: number) => onChange({ ...recipe, length }),
				};
	return (
		<div className="grid grid-cols-[var(--form-label,8.5rem)_minmax(0,1fr)] phone:grid-cols-1">
			<fieldset
				aria-label={m.form_password_generate()}
				className="col-start-2 mr-(--form-aside,0px) -ml-inset grid gap-2.5 rounded-in bg-quiet px-inset pt-2.5 pb-3 text-ink-soft text-small phone:col-start-1 phone:mx-0 phone:p-3.5"
			>
				<div className="grid grid-cols-[auto_1fr_4.75rem] items-center gap-3 whitespace-nowrap">
					{m.form_password_length()}
					<Slider
						aria-label={m.form_password_length()}
						autoFocus
						min={size.min}
						max={size.max}
						value={size.value}
						aria-valuetext={size.word}
						onChange={size.change}
					/>
					<output className="text-right text-ink tabular-nums">
						{size.word}
					</output>
				</div>
				<div className="flex flex-wrap items-center gap-x-5 gap-y-2">
					<Segmented
						label={m.form_password_kind()}
						value={recipe.type}
						onChange={onKind}
						options={[
							{ value: "characters", label: m.form_password_characters() },
							{ value: "words", label: m.form_password_words() },
						]}
						className="mr-auto"
					/>
					{recipe.type === "words" ? (
						<span className="text-ink-quiet">
							{m.form_password_words_why()}
						</span>
					) : (
						<>
							<RecipeSwitch
								label={m.form_password_numbers()}
								isOn={recipe.digits}
								onChange={(digits) => onChange({ ...recipe, digits })}
							/>
							<RecipeSwitch
								label={m.form_password_symbols()}
								isOn={recipe.symbols}
								onChange={(symbols) => onChange({ ...recipe, symbols })}
							/>
						</>
					)}
				</div>
			</fieldset>
		</div>
	);
}

function RecipeSwitch({
	label,
	isOn,
	onChange,
}: {
	label: string;
	isOn: boolean;
	onChange: (isOn: boolean) => void;
}) {
	const id = useId();
	return (
		<label
			htmlFor={id}
			className="inline-flex min-h-7 cursor-pointer items-center gap-2 phone:min-h-9"
		>
			{label}
			<Switch id={id} checked={isOn} onCheckedChange={onChange} />
		</label>
	);
}

/** Small things that somebody can do, below a field. */
export const Links = ({
	className,
	children,
}: {
	className?: string;
	children: ReactNode;
}) => (
	<div className={cn("flex flex-wrap items-center gap-x-3.5", className)}>
		{children}
	</div>
);

export const QuietLink = (props: Parameters<typeof Button>[0]) => (
	<Button variant="quietLink" {...props} />
);
