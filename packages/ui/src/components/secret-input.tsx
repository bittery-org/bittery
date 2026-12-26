import { useI18n } from "@bittery/i18n/react";
import { type KeyboardEvent, type ReactNode, useState } from "react";
import { IconEye, IconEyeOff } from "../icons";
import { cn } from "../lib/utils";
import { IconButton } from "./icon-button";
import { SilentInput } from "./input";
import { ColoredSecret } from "./secret";

/** More dots than this could not scroll along with what somebody writes, so the browser paints its own. */
const DOTS_UP_TO = 38;

const writing =
	"font-mono text-small [font-feature-settings:'zero'] phone:text-row";

/** For the field and for its painted copy, so that both break their lines at the same letters. */
const wrapping = cn(
	writing,
	"col-start-1 row-start-1 min-h-9 whitespace-pre-wrap py-2 pr-10 pl-(--secret-edge,0.75rem) leading-5 [overflow-wrap:anywhere] phone:min-h-11 phone:py-2.75 phone:pr-12 phone:pl-4 phone:leading-5.5",
	"phone:group-data-word-inside/field:min-h-14 phone:group-data-word-inside/field:pt-6.75 phone:group-data-word-inside/field:pb-1.75",
	"group-data-tall/field:min-h-14 group-data-tall/field:pt-7 group-data-tall/field:pb-2 group-data-tall/field:pl-4",
);

/**
 * Dots, and an eye that shows what is behind them. A shown secret has its colours and as many lines as
 * it needs, because somebody wants to read all of it. Colours and dots are painted above the field, whose
 * own writing is transparent.
 *
 * The browser fills in a password that it has saved, also where `autocomplete` is "off", and the user name
 * above it. Only `new-password` stops it. A field to sign in or to unlock says that it is one.
 */
export function SecretInput({
	value,
	isOpen = false,
	className,
	children,
	onValueChange,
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
	/** A sign beside the eye needs room as well. */
	const room = children && !isOpen && "pr-17";
	// An import can bring a secret with several lines. A field of one line would drop their ends.
	const hasLines = /[\r\n]/.test(value);
	const hasDots =
		!isShown && !hasLines && value !== "" && value.length <= DOTS_UP_TO;
	return (
		<span className="relative grid min-w-0 flex-1">
			{isShown || hasLines ? (
				<>
					<SilentInput
						render={<textarea rows={1} />}
						autoComplete="new-password"
						value={value}
						// It has several lines only to show them. A new secret is one line.
						onValueChange={(next, details) =>
							onValueChange?.(
								hasLines ? next : next.replace(/[\r\n]+/g, ""),
								details,
							)
						}
						onKeyDown={sendForm}
						className={cn(
							wrapping,
							"h-full resize-none overflow-hidden text-transparent caret-ink placeholder:font-sans placeholder:text-row phone:h-full phone:group-data-word-inside/field:h-full group-data-tall/field:h-full",
							!isShown && "text-ink-soft [-webkit-text-security:disc]",
							room,
							className,
						)}
						{...props}
					/>
					<span
						aria-hidden
						className={cn(
							wrapping,
							"pointer-events-none z-1",
							!isShown && "invisible",
							room,
						)}
					>
						<ColoredSecret>{value}</ColoredSecret>
					</span>
				</>
			) : (
				<SilentInput
					type="password"
					autoComplete="new-password"
					value={value}
					onValueChange={onValueChange}
					className={cn(
						writing,
						"pr-10 pl-(--secret-edge,0.75rem) placeholder:font-sans placeholder:text-row phone:pr-12",
						hasDots && "text-transparent caret-ink",
						room,
						className,
					)}
					{...props}
				/>
			)}
			{hasDots && (
				<span
					aria-hidden
					className={cn(
						writing,
						"pointer-events-none absolute inset-0 flex items-center px-(--secret-edge,0.75rem) phone:px-4 phone:group-data-word-inside/field:pt-5 group-data-tall/field:px-4 group-data-tall/field:pt-5",
					)}
				>
					{/* One dot for each sign, as wide as a sign of this writing is. */}
					<span
						className="h-1.25 bg-[radial-gradient(circle,var(--color-dot)_0.15625rem,transparent_0.1875rem)] bg-[length:0.6em_100%]"
						style={{ width: `${value.length * 0.6}em` }}
					/>
				</span>
			)}
			<span className="absolute inset-y-0 right-1 z-2 flex items-center">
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

/** Enter saves the form, as it does in every other field of one line. */
function sendForm(event: KeyboardEvent<HTMLElement>) {
	if (event.key !== "Enter" || event.nativeEvent.isComposing) return;
	event.preventDefault();
	event.currentTarget.closest("form")?.requestSubmit();
}
