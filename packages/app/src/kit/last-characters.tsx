import { useI18n } from "@bittery/i18n/react";
import { cn, Field, GroupedInput } from "@bittery/ui";

const LENGTH = 5;

export const areLastCharacters = (typed: string, key: string): boolean =>
	typed.length === LENGTH && key.endsWith(typed);

/** Whoever can write the end of the Secret Key has the sheet at hand. */
export function LastCharactersField({
	value,
	onChange,
	error,
	isTall,
}: {
	value: string;
	onChange: (value: string) => void;
	error?: string;
	isTall?: boolean;
}) {
	const { m } = useI18n();
	return (
		<Field label={m.kit_check_field()} error={error} isTall={isTall}>
			<GroupedInput
				id="last-characters"
				data-first-focus
				autoFocus={isTall}
				autoCapitalize="characters"
				value={value}
				onChange={onChange}
				format={(raw) =>
					raw
						.toUpperCase()
						.replace(/[^A-Z0-9]/g, "")
						.slice(0, LENGTH)
				}
				placeholder={isTall ? "·".repeat(LENGTH) : undefined}
				className={cn(
					"font-mono tracking-key [font-feature-settings:'zero']",
					!isTall && "w-32 phone:w-full",
				)}
			/>
		</Field>
	);
}
