import { useI18n } from "@bittery/i18n/react";
import { type ReactNode, useState } from "react";
import { IconEye, IconEyeOff } from "../icons";
import { cn } from "../lib/utils";
import { IconButton } from "./icon-button";
import { SilentInput } from "./input";
import { ColoredSecret } from "./secret";

/** Longer than this, the painted copy could not scroll along with what somebody writes. */
const PAINTED_UP_TO = 38;

/**
 * Dots, and an eye that shows what is behind them. Digits and symbols have their colours then. Both are
 * painted above the field, whose own writing is transparent.
 */
export function SecretInput({
	value,
	isOpen = false,
	className,
	children,
	...props
}: Omit<Parameters<typeof SilentInput>[0], "value"> & {
	value: string;
	/** For a secret that is only being made. Nobody has to uncover it, so there is no eye. */
	isOpen?: boolean;
	/** Signs beside the eye. */
	children?: ReactNode;
}) {
	const { m } = useI18n();
	const [isUncovered, setIsUncovered] = useState(false);
	const isShown = isOpen || isUncovered;
	const isPainted = value !== "" && value.length <= PAINTED_UP_TO;
	return (
		<span className="relative block min-w-0 flex-1">
			<SilentInput
				type={isShown ? "text" : "password"}
				value={value}
				className={cn(
					"pr-10 font-mono text-small [font-feature-settings:'zero'] placeholder:font-sans placeholder:text-row phone:pr-12 phone:text-row",
					isPainted && "text-transparent caret-ink",
					className,
				)}
				{...props}
			/>
			{isPainted && (
				<span
					aria-hidden
					className="pointer-events-none absolute inset-0 flex items-center whitespace-pre px-3 font-mono text-small [font-feature-settings:'zero'] phone:px-4 phone:text-row phone:group-data-word-inside/field:pt-5 group-data-tall/field:px-4 group-data-tall/field:pt-5"
				>
					{isShown ? (
						<ColoredSecret>{value}</ColoredSecret>
					) : (
						// One dot for each sign, as wide as a sign of this writing is.
						<span
							className="h-1.25 bg-[radial-gradient(circle,var(--color-ink-soft)_0.15625rem,transparent_0.1875rem)] bg-[length:0.6em_100%]"
							style={{ width: `${value.length * 0.6}em` }}
						/>
					)}
				</span>
			)}
			<span className="absolute inset-y-0 right-1 flex items-center">
				{children}
				{!isOpen && (
					<IconButton
						label={isShown ? m.ui_hide() : m.ui_show()}
						onClick={() => setIsUncovered(!isUncovered)}
						className="text-ink-quiet"
					>
						{isShown ? <IconEyeOff /> : <IconEye />}
					</IconButton>
				)}
			</span>
		</span>
	);
}
