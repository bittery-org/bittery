import { useI18n } from "@bittery/i18n/react";
import { DigitsInput } from "@bittery/ui";
import { IconCircleAlert } from "@bittery/ui/icons";

/** The six digits from an email, and what is wrong with them. */
export function CodeInput({
	value,
	onChange,
	error,
}: {
	value: string;
	onChange: (value: string) => void;
	error?: string;
}) {
	const { m } = useI18n();
	return (
		<div data-testid="code-input">
			<DigitsInput
				value={value}
				onChange={onChange}
				label={m.recover_code()}
				isInvalid={Boolean(error)}
				autoFocus
			/>
			{error && (
				<p
					role="alert"
					className="mt-1.5 flex animate-rise gap-1.5 text-danger-ink text-tiny leading-4.5 [&_svg]:mt-0.5 [&_svg]:size-3.5"
				>
					<IconCircleAlert />
					{error}
				</p>
			)}
		</div>
	);
}
