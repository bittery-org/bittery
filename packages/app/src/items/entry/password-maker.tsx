import type {
	NewPassword,
	PasswordRecipe,
} from "@bittery/client-runtime/client";
import { errorText, isCancelled } from "@bittery/client-runtime/presentation";
import { useRuntimeClient } from "@bittery/client-runtime/react";
import { getLocale } from "@bittery/i18n/paraglide/runtime";
import { useI18n } from "@bittery/i18n/react";
import { cn, Segmented, Slider, Switch } from "@bittery/ui";
import { IconCheck } from "@bittery/ui/icons";
import { useId, useRef, useState } from "react";
import { useToast } from "../../frame/messages";
import { useRatePassword } from "../../security/password-rating";

type Kind = PasswordRecipe["type"];
type Recipes = { [Each in Kind]: Extract<PasswordRecipe, { type: Each }> };

type PasswordMaker = ReturnType<typeof usePasswordMaker>;

/** Asks Core for a password, and keeps how the last one of each kind was made. */
export function usePasswordMaker(onMade?: (password: string) => void) {
	const toast = useToast();
	const runtime = useRuntimeClient();
	const [made, setMade] = useState<NewPassword | null>(null);
	const [kind, setKind] = useState<Kind>("characters");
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
	/** Whoever drags the slider asks faster than Core answers. Only the last answer counts. */
	const asked = useRef(0);
	const recipe: PasswordRecipe = recipes[kind];

	return {
		/** Nothing until one was made, and after it was forgotten. */
		made,
		recipe,
		recipes,
		make: async (next: PasswordRecipe = recipe) => {
			setKind(next.type);
			setRecipes((now) => ({ ...now, [next.type]: next }));
			const request = ++asked.current;
			try {
				const answer = await runtime.makePassword(next);
				if (request !== asked.current) return;
				setMade(answer);
				onMade?.(answer.password);
			} catch (error) {
				if (!isCancelled(error)) toast.error(errorText(error));
			}
		},
		forget: () => {
			asked.current++;
			setMade(null);
		},
	};
}

const looks: Record<NewPassword["strength"], string> = {
	weak: "text-danger-ink",
	fair: "text-ink-quiet",
	strong: "text-good",
};

export function Quality({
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
	const rate = useRatePassword(made === null);
	const known = made?.strength ?? rate?.(password);
	// The first letters are always weak. Until that is known, the word only keeps its place.
	const quality = known ?? "weak";
	const word = {
		strong: m.form_password_strong,
		fair:
			made?.recipe.type === "words"
				? m.form_password_fair_words
				: m.form_password_fair,
		weak: m.form_password_weak,
	}[quality]();
	return (
		<span
			className={cn(
				"inline-flex items-center gap-1.5",
				looks[quality],
				!known && "invisible",
			)}
		>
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
export function RecipeFields({
	maker: { recipe, recipes, make },
	autoFocus = false,
	hasLines = false,
	className,
}: {
	maker: PasswordMaker;
	autoFocus?: boolean;
	/** Each of them in a line of its own, like the settings. */
	hasLines?: boolean;
	className?: string;
}) {
	const { m } = useI18n();
	const line =
		hasLines &&
		"flex min-h-12 items-center justify-between gap-3 border-t py-2 text-ink text-row";
	const onChange = (next: PasswordRecipe) => void make(next);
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
		<fieldset
			aria-label={m.form_password_generate()}
			className={cn(
				"grid text-ink-soft text-small",
				!hasLines && "gap-2.5",
				className,
			)}
		>
			<div
				className={cn(
					line ||
						"grid grid-cols-[auto_1fr_4.75rem] items-center gap-3 whitespace-nowrap",
					hasLines && "*:first:flex-1",
				)}
			>
				{m.form_password_length()}
				<Slider
					aria-label={m.form_password_length()}
					autoFocus={autoFocus}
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
			<div
				className={
					hasLines ? "contents" : "flex flex-wrap items-center gap-x-5 gap-y-2"
				}
			>
				<div className={line || "contents"}>
					<Segmented
						label={m.form_password_kind()}
						value={recipe.type}
						onChange={(kind) => onChange(recipes[kind])}
						options={[
							{ value: "characters", label: m.form_password_characters() },
							{ value: "words", label: m.form_password_words() },
						]}
						className="mr-auto"
					/>
				</div>
				{recipe.type === "words" ? (
					<span className={line || "text-ink-quiet"}>
						{m.form_password_words_why()}
					</span>
				) : (
					<>
						<RecipeSwitch
							className={line}
							label={m.form_password_numbers()}
							isOn={recipe.digits}
							onChange={(digits) => onChange({ ...recipe, digits })}
						/>
						<RecipeSwitch
							className={line}
							label={m.form_password_symbols()}
							isOn={recipe.symbols}
							onChange={(symbols) => onChange({ ...recipe, symbols })}
						/>
					</>
				)}
			</div>
		</fieldset>
	);
}

function RecipeSwitch({
	label,
	isOn,
	onChange,
	className,
}: {
	label: string;
	isOn: boolean;
	onChange: (isOn: boolean) => void;
	className?: string | false;
}) {
	const id = useId();
	return (
		<label
			htmlFor={id}
			className={cn(
				"cursor-pointer",
				className || "inline-flex min-h-7 items-center gap-2 phone:min-h-11",
			)}
		>
			{label}
			<Switch id={id} checked={isOn} onCheckedChange={onChange} />
		</label>
	);
}
