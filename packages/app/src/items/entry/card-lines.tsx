import { useI18n } from "@bittery/i18n/react";
import { detectCardBrand, formatCardNumber } from "@bittery/shared/credit-card";
import { cn, Field, GroupedInput, SecretInput, Textarea } from "@bittery/ui";
import type { TextName } from "./draft";
import { OptionalLineOf, TextLine, useProblem, useText } from "./lines";
import { useEntry } from "./use-entry-form";

const digitsOf = (text: string, most: number) =>
	text.replace(/\D/g, "").slice(0, most);

/** 4242 4242 4242 4242, as it stands on the card. */
const asNumber = (text: string) => {
	const digits = digitsOf(text, 19);
	return formatCardNumber(digits, detectCardBrand(digits));
};

/** 08 / 29. The line comes by itself, and goes again with the digit in front of it. */
const asExpiry = (text: string, before: string) => {
	const digits = digitsOf(text, 4);
	const isDeleting = text.length < before.length;
	return digits.length > 2 || (digits.length === 2 && !isDeleting)
		? `${digits.slice(0, 2)} / ${digits.slice(2)}`
		: digits;
};

export function CardLines() {
	const { m } = useI18n();
	const number = useText("cardNumber");
	const expiry = useText("expiryDate");
	return (
		<>
			<Field label={m.item_step_number()} error={useProblem("cardNumber")}>
				<GroupedInput
					{...grouped(number)}
					format={asNumber}
					inputMode="numeric"
					className={digits}
				/>
			</Field>
			<div className="contents phone:grid phone:grid-cols-3 phone:gap-2">
				<Field label={m.item_step_expiry()} error={useProblem("expiryDate")}>
					<GroupedInput
						{...grouped(expiry)}
						format={(text) => asExpiry(text, expiry.value)}
						inputMode="numeric"
						placeholder={m.form_expiry_ask()}
						className="w-22 phone:w-full"
					/>
				</Field>
				<CodeOnCard name="cvv" label={m.item_step_cvv()} longest={4} />
				<CodeOnCard name="pin" label={m.item_value_pin()} longest={6} />
			</div>
			<TextLine name="cardholderName" label={m.form_holder()} />
			<LongLine line="billingAddress" label={m.item_value_billing_address()} />
		</>
	);
}

const digits = "font-mono text-small phone:text-row";

const grouped = ({ onValueChange, ...text }: ReturnType<typeof useText>) => ({
	...text,
	onChange: onValueChange,
});

function CodeOnCard({
	name,
	label,
	longest,
}: {
	name: "cvv" | "pin";
	label: string;
	longest: number;
}) {
	const { start } = useEntry();
	const text = useText(name);
	const isStored = start.text[name] !== "";
	return (
		<Field label={label}>
			<div
				className={cn(
					"w-22 phone:w-full",
					// The eye stands below the word, beside the dots. There is no room for both in one line.
					isStored && "w-28 phone:[&_button]:mt-5",
				)}
			>
				<SecretInput
					{...text}
					isOpen={!isStored}
					onValueChange={(value) =>
						text.onValueChange(digitsOf(value, longest))
					}
					inputMode="numeric"
				/>
			</div>
		</Field>
	);
}

/** Several lines that somebody has added, like a note. */
export function LongLine({
	line,
	label,
	isAlwaysThere = false,
}: {
	line: TextName & ("notes" | "billingAddress");
	label: string;
	/** Nobody has to add it, and nobody can take it away. */
	isAlwaysThere?: boolean;
}) {
	const { onValueChange, ...text } = useText(line);
	const field = (
		<Textarea
			{...text}
			onChange={(event) => onValueChange(event.target.value)}
			className={isAlwaysThere ? "min-h-9" : "min-h-19 phone:min-h-21.5"}
		/>
	);
	return isAlwaysThere ? (
		<Field label={label} wordAbove>
			{field}
		</Field>
	) : (
		<OptionalLineOf line={line} label={label} wordAbove>
			{field}
		</OptionalLineOf>
	);
}

/** The text of a note, with room for more of it. */
export function NoteLine() {
	const { m } = useI18n();
	const { onValueChange, ...text } = useText("note");
	return (
		<Field label={m.form_text()} wordAbove>
			<Textarea
				{...text}
				onChange={(event) => onValueChange(event.target.value)}
				className="min-h-44 phone:min-h-49"
			/>
		</Field>
	);
}
