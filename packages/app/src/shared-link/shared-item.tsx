import { useI18n } from "@bittery/i18n/react";
import type { SharedItemPayload } from "@bittery/shared/types";
import {
	Button,
	ColoredSecret,
	CopyButton,
	cn,
	HiddenSecret,
	Tile,
} from "@bittery/ui";
import { useEffect, useRef, useState } from "react";
import { CodeRing } from "../items/code-ring";
import { itemSigns } from "../items/item-tile";
import { useSharedCode } from "../items/one-time-code";
import { SharedRow } from "./shared-row";
import { mainOf, rowsOf } from "./shared-rows";
import { useCopyShared } from "./use-copy-shared";

/** Everything that was shared. */
export function SharedItem({
	item,
	from,
	until,
	opensOnce,
}: {
	item: SharedItemPayload;
	/** Who sent it, if they say so. */
	from: string | null;
	/** Until when the link opens, in words. */
	until: string | null;
	/** This is the only time it is shown. */
	opensOnce: boolean;
}) {
	const { m } = useI18n();
	const heading = useRef<HTMLHeadingElement>(null);
	useEffect(() => heading.current?.focus({ preventScroll: true }), []);
	const about = [
		from && m.share_page_from({ name: from }),
		until && !opensOnce && m.share_page_until({ date: until }),
	]
		.filter(Boolean)
		.join(" · ");
	const main = mainOf(item);
	const rows = rowsOf(item, main, m);
	const Sign = itemSigns[item.category];
	return (
		<div data-testid="shared-item">
			<header className="flex items-center gap-3.5 px-6 pt-6 pb-4 phone:px-5 phone:pt-5">
				<Tile
					name={item.title}
					sign={Sign && <Sign />}
					className="size-12 text-[1.25rem]"
				/>
				<div className="min-w-0">
					<h1
						ref={heading}
						tabIndex={-1}
						className="font-semibold text-title leading-[1.2] tracking-hero outline-none [overflow-wrap:anywhere]"
					>
						{item.title}
					</h1>
					{about && (
						<p className="mt-0.5 text-ink-quiet text-small [overflow-wrap:anywhere]">
							{about}
						</p>
					)}
				</div>
			</header>
			{opensOnce && (
				<p className="mx-6 mb-4 text-ink-soft text-small phone:mx-5">
					<b className="font-semibold text-ink">{m.share_page_now()}</b>{" "}
					{m.share_page_now_text()}
				</p>
			)}
			{main === "code" ? (
				<MainCode item={item} />
			) : (
				main && <MainSecret name={main} value={item[main] ?? ""} />
			)}
			<div className="pt-2 pr-4 pb-4 pl-6 phone:pt-1.5 phone:pr-3 phone:pb-3 phone:pl-5">
				{main !== "code" && item.totpSecret && <CodeRow item={item} />}
				{rows.map((row, at) => (
					<SharedRow
						// biome-ignore lint/suspicious/noArrayIndexKey: the rows of a shared Item never change
						key={at}
						{...row}
						label={
							row.kind === "link" && rows[at + 1]?.label === row.label
								? m.item_value_websites()
								: row.label
						}
						place={`shared-${at}`}
						// Several websites are one thing: the word stands once.
						isMore={row.kind === "link" && rows[at - 1]?.label === row.label}
					/>
				))}
			</div>
		</div>
	);
}

const mainBox = "mx-3 grid gap-2 rounded-in bg-well p-3.5 shadow-well";
const mainButton = "h-11 text-value phone:h-12 phone:text-row";

function MainSecret({
	name,
	value,
}: {
	name: "password" | "cardNumber";
	value: string;
}) {
	const { m } = useI18n();
	const copy = useCopyShared();
	const [isShown, setIsShown] = useState(false);
	const isPassword = name === "password";
	const label = isPassword ? m.item_step_password() : m.item_step_number();
	return (
		<div className={mainBox} data-testid="shared-main">
			<span className="text-ink-quiet text-small">{label}</span>
			<div className="flex min-h-9 items-center font-medium font-mono text-big leading-7 [font-feature-settings:'zero'] [overflow-wrap:anywhere]">
				{isShown ? (
					<span className="select-all">
						{isPassword ? <ColoredSecret>{value}</ColoredSecret> : value}
					</span>
				) : isPassword ? (
					<HiddenSecret size="big" />
				) : (
					<span role="img" aria-label={m.ui_ends_in({ end: value.slice(-4) })}>
						•••• •••• •••• {value.slice(-4)}
					</span>
				)}
			</div>
			<div className="mt-1.5 flex gap-2">
				<CopyButton
					variant="main"
					place="shared-main"
					aria-label={m.item_copy_step({ label })}
					onClick={() =>
						copy(
							isPassword ? value : value.replace(/\s/g, ""),
							label,
							"shared-main",
							true,
						)
					}
					className={cn(mainButton, "flex-[1.6]")}
				>
					{m.item_copy()}
				</CopyButton>
				<Button
					onClick={() => setIsShown(!isShown)}
					className={cn(mainButton, "flex-1")}
				>
					{isShown ? m.ui_hide() : m.ui_show()}
				</Button>
			</div>
		</div>
	);
}

function MainCode({ item }: { item: SharedItemPayload }) {
	const { m } = useI18n();
	const copy = useCopyShared();
	const code = useSharedCode(item);
	const label = m.item_step_code();
	return (
		<div className={mainBox} data-testid="shared-main">
			<span className="flex justify-between text-ink-quiet text-small">
				{label}
				{code && <CodeRing period={item.totpPeriod} />}
			</span>
			<div className="flex min-h-9 items-center gap-2 font-semibold text-[1.875rem] leading-9 tabular-nums tracking-key">
				{code
					? code.map((half, at) => (
							<span key={at === 0 ? "a" : "b"}>{half}</span>
						))
					: code === null && (
							<span className="font-normal text-row text-danger-ink">
								{m.item_code_broken()}
							</span>
						)}
			</div>
			{code && (
				<CopyButton
					variant="main"
					place="shared-main"
					onClick={() => copy(code.join(""), label, "shared-main", true)}
					className={cn(mainButton, "mt-1.5")}
				>
					{m.item_copy()}
				</CopyButton>
			)}
		</div>
	);
}

function CodeRow({ item }: { item: SharedItemPayload }) {
	const { m } = useI18n();
	const code = useSharedCode(item);
	if (!code) return null;
	return (
		<SharedRow
			label={m.item_step_code()}
			value={code.join("")}
			place="shared-code"
			isMore={false}
		>
			<span className="flex items-center gap-3 tabular-nums">
				{code.join(" ")}
				<CodeRing period={item.totpPeriod} />
			</span>
		</SharedRow>
	);
}
