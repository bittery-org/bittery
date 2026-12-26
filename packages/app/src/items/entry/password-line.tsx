import { useI18n } from "@bittery/i18n/react";
import { Button, cn, Field, IconButton, SecretInput } from "@bittery/ui";
import { IconRefresh } from "@bittery/ui/icons";
import { type ReactNode, useRef, useState } from "react";
import { useText } from "./lines";
import { MadeEarlier } from "./made-passwords";
import { Quality, RecipeFields, usePasswordMaker } from "./password-maker";
import { useEntry } from "./use-entry-form";

/** A password: written, pasted or made. What is new is judged, and the generator opens below its field. */
export function PasswordLine({
	isShort = false,
}: {
	/** There is no room beside the field, so its button is a sign in it. */
	isShort?: boolean;
}) {
	const { m } = useI18n();
	const { isNew, start, writeMade } = useEntry();
	const text = useText("password");
	const { value, onValueChange: write } = text;
	const input = useRef<HTMLInputElement>(null);
	const maker = usePasswordMaker(writeMade);
	const { made, make } = maker;
	const recipe = made?.recipe;
	const [isAdjusting, setIsAdjusting] = useState(false);
	const isChanged = value !== start.text.password;
	const forgetMade = () => {
		maker.forget();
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
					{(isNew ? recipe : isShort) && (
						<IconButton
							autoFocus={isNew}
							label={
								recipe ? m.form_password_another() : m.form_password_generate()
							}
							onClick={() => void make(recipe)}
							className={cn("text-ink-quiet", isShort && "order-last")}
						>
							<IconRefresh />
						</IconButton>
					)}
				</SecretInput>
				{!isNew && !isShort && (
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
				<div className="grid grid-cols-[var(--form-label,8.5rem)_minmax(0,1fr)] phone:grid-cols-1">
					<div className="col-start-2 mr-(--form-aside,0px) -ml-inset grid gap-3 rounded-in bg-quiet px-inset pt-2.5 pb-3 text-small phone:col-start-1 phone:mx-0 phone:p-3.5">
						<RecipeFields autoFocus maker={maker} />
						<MadeEarlier now={value} />
					</div>
				</div>
			)}
		</>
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
