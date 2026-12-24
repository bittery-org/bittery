import { useI18n } from "@bittery/i18n/react";
import { Fragment } from "react";
import { cn } from "../lib/utils";

const looks = { digit: "text-brand", symbol: "text-symbol", letter: undefined };

/** Digits and symbols each have a colour, so that nobody takes an l for a 1. */
export function ColoredSecret({ children }: { children: string }) {
	const parts = children.match(/\d+|[\p{L}\s]+|[^\d\p{L}\s]+/gu) ?? [];
	let at = 0;
	return parts.map((part) => {
		const key = at;
		at += part.length;
		const look = /^\d/.test(part)
			? looks.digit
			: /^[\p{L}\s]/u.test(part)
				? looks.letter
				: looks.symbol;
		return look ? (
			<span key={key} className={look}>
				{part}
			</span>
		) : (
			<Fragment key={key}>{part}</Fragment>
		);
	});
}

/** A secret that somebody wants to see. One click marks all of it. */
export function Secret({
	children,
	className,
}: {
	children: string;
	className?: string;
}) {
	return (
		<span
			className={cn(
				"select-all font-mono font-quiet text-lead leading-[1.3] tracking-lead [font-feature-settings:'zero'] [overflow-wrap:anywhere]",
				className,
			)}
		>
			<ColoredSecret>{children}</ColoredSecret>
		</span>
	);
}

/** Always as many dots, whatever is behind them: their number would tell how long it is. */
export function HiddenSecret({
	size = "small",
	end,
	length,
}: {
	size?: "small" | "big";
	/** Only for what always has as many signs, like a security code. */
	length?: number;
	/** The last four digits of a card, which everybody may see. */
	end?: string;
}) {
	const { m } = useI18n();
	const isBig = size === "big";
	const groups = end
		? [4, 4, 4]
		: Array<number>(length ?? (isBig ? 12 : 8)).fill(1);
	return (
		<span
			role="img"
			aria-label={end ? m.ui_ends_in({ end }) : m.ui_hidden()}
			// Written from the right, so that what does not fit wraps out of sight and the end stays.
			className={cn(
				"flex h-6 flex-row-reverse flex-wrap content-start justify-end overflow-hidden pl-px",
				isBig ? "gap-x-2" : "gap-x-1.25",
				end && "gap-x-4",
			)}
		>
			{end && (
				<b className="flex h-6 items-center font-mono font-quiet text-secret leading-none tracking-[-0.015em] phone:font-medium phone:text-lead">
					{end}
				</b>
			)}
			{groups.map((dots, group) => (
				<span
					// biome-ignore lint/suspicious/noArrayIndexKey: a group is nothing but its place
					key={group}
					className={cn(
						"flex h-6 items-center gap-2",
						// The phone has room for one group of a card, and for eight dots.
						end && "phone:nth-[n+3]:hidden",
						isBig && !end && "phone:nth-[n+9]:hidden",
					)}
				>
					{Array.from({ length: dots }, (_, dot) => (
						<span
							// biome-ignore lint/suspicious/noArrayIndexKey: a dot is nothing but its place
							key={dot}
							className={cn(
								"rounded-full",
								isBig
									? "size-2 bg-ink phone:size-2.25"
									: "size-1.25 bg-ink-soft",
							)}
						/>
					))}
				</span>
			))}
		</span>
	);
}
