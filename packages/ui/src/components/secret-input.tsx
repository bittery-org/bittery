import { useI18n } from "@bittery/i18n/react";
import { type ReactNode, useState } from "react";
import { IconEye, IconEyeOff } from "../icons";
import { cn } from "../lib/utils";
import { IconButton } from "./icon-button";
import { Input } from "./input";
import { ColoredSecret } from "./secret";

/** Longer than this, the coloured copy could not scroll along with what somebody writes. */
const COLORED_UP_TO = 38;

/** Dots, and an eye that shows what is behind them. Digits and symbols have their colours then. */
export function SecretInput({
	value,
	className,
	children,
	...props
}: Omit<Parameters<typeof Input>[0], "value"> & {
	value: string;
	/** Signs beside the eye. */
	children?: ReactNode;
}) {
	const { m } = useI18n();
	const [isShown, setIsShown] = useState(false);
	const isColored = isShown && value !== "" && value.length <= COLORED_UP_TO;
	return (
		<span className="relative block min-w-0 flex-1">
			<Input
				type={isShown ? "text" : "password"}
				value={value}
				className={cn(
					"pr-10 font-mono text-small [font-feature-settings:'zero'] placeholder:font-sans placeholder:text-row phone:pr-12 phone:text-row",
					isColored && "text-transparent caret-ink",
					className,
				)}
				{...props}
			/>
			{isColored && (
				<span
					aria-hidden
					className="pointer-events-none absolute inset-0 flex items-center whitespace-pre px-3 font-mono text-small [font-feature-settings:'zero'] phone:px-4 phone:text-row phone:group-data-word-inside/field:pt-5 group-data-tall/field:px-4 group-data-tall/field:pt-5"
				>
					<ColoredSecret>{value}</ColoredSecret>
				</span>
			)}
			<span className="absolute inset-y-0 right-1 flex items-center">
				{children}
				<IconButton
					label={isShown ? m.ui_hide() : m.ui_show()}
					onClick={() => setIsShown(!isShown)}
					className="text-ink-quiet"
				>
					{isShown ? <IconEyeOff /> : <IconEye />}
				</IconButton>
			</span>
		</span>
	);
}
