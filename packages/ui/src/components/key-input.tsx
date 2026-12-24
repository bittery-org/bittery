import { useI18n } from "@bittery/i18n/react";
import { IconCheck } from "../icons";
import { cn } from "../lib/utils";
import { Field } from "./field";
import { GroupedInput } from "./input";

/** Letters and digits in the groups that are printed on the Emergency Kit. */
export function groupKey(raw: string, groups: readonly number[]): string {
	const signs = raw.toUpperCase().replace(/[^A-Z0-9]/g, "");
	const parts: string[] = [];
	let at = 0;
	for (const length of groups) {
		parts.push(signs.slice(at, at + length));
		at += length;
	}
	return parts.filter(Boolean).join("-");
}

/** A Secret Key or a Recovery Key. It groups itself and says how much is missing. */
export function KeyField({
	label,
	value,
	onChange,
	groups,
	error,
}: {
	label: string;
	value: string;
	onChange: (value: string) => void;
	groups: readonly number[];
	error?: string;
}) {
	const { m } = useI18n();
	const missing =
		groups.reduce((sum, length) => sum + length, 0) -
		value.replaceAll("-", "").length;
	const isComplete = missing === 0;
	return (
		<Field
			label={label}
			error={error}
			hint={
				value === "" ? undefined : isComplete ? (
					<span className="inline-flex items-center gap-1.5 text-good">
						<IconCheck className="size-3.5" />
						{m.ui_key_complete()}
					</span>
				) : (
					m.ui_key_missing({ count: missing })
				)
			}
		>
			<GroupedInput
				value={value}
				onChange={onChange}
				format={(raw) => groupKey(raw, groups)}
				autoCapitalize="characters"
				className={cn("font-mono tracking-key phone:text-small")}
			/>
		</Field>
	);
}
