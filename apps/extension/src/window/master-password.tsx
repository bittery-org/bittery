import { useI18n } from "@bittery/i18n/react";
import { Button, cn } from "@bittery/ui";
import type { ComponentProps } from "react";

/** The one field for the master password, with the button that sends it. */
export function MasterPassword({
	action,
	busy,
	isWrong = false,
	isReady = true,
	disabled,
	...input
}: Omit<ComponentProps<"input">, "type"> & {
	/** What happens with it: "Unlock". */
	action: string;
	busy?: string | false;
	isWrong?: boolean;
	isReady?: boolean;
}) {
	const { m } = useI18n();
	return (
		<div className="relative">
			<input
				type="password"
				aria-label={m.master_password()}
				aria-invalid={isWrong || undefined}
				placeholder={m.master_password()}
				disabled={disabled}
				className={cn(
					"h-wide w-full rounded-full bg-well pr-32 pl-4.5 text-value shadow-well outline-none transition-shadow placeholder:text-ink-quiet placeholder:opacity-100 focus:shadow-ring focus-visible:outline-none disabled:opacity-45",
					isWrong &&
						"shadow-[inset_0_0_0_1.5px_var(--color-danger-ink)] focus:shadow-[inset_0_0_0_1.5px_var(--color-danger-ink)]",
				)}
				{...input}
			/>
			<Button
				type="submit"
				variant="main"
				busy={busy}
				disabled={disabled || !isReady}
				className="absolute top-1 right-1"
			>
				{action}
			</Button>
		</div>
	);
}
