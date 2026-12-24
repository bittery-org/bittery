import { useI18n } from "@bittery/i18n/react";
import { CopySign, cn, IconButton, useCopied } from "@bittery/ui";
import { IconArrowUpRight, IconEye, IconEyeOff } from "@bittery/ui/icons";
import { type ReactNode, useState } from "react";
import type { Row } from "./shared-rows";
import { useCopyShared } from "./use-copy-shared";

/** Somebody else wrote this address. Only a website opens from it. */
function websiteOf(value: string): string | null {
	const address = value.includes("://") ? value : `https://${value}`;
	return /^https?:/i.test(address) && URL.canParse(address) ? address : null;
}

const sign =
	"size-10 phone:row-span-2 phone:row-start-1 phone:size-11 phone:self-center";

/** One value that the recipient can copy. */
export function SharedRow({
	label,
	value,
	kind,
	copies = value,
	hint,
	isAlone = false,
	place,
	isMore,
	children,
}: Row & {
	place: string;
	/** It belongs to the row above. */
	isMore: boolean;
	children?: ReactNode;
}) {
	const { m } = useI18n();
	const copy = useCopyShared();
	const copied = useCopied(place);
	const [isShown, setIsShown] = useState(false);
	const isHidden = kind === "secret" && !isShown;
	const website = kind === "link" ? websiteOf(copies) : null;
	return (
		<div
			data-testid="shared-row"
			data-label={label}
			className={cn(
				"group/copy grid min-h-12 grid-cols-[8.5rem_minmax(0,1fr)_auto_auto] items-center phone:min-h-0 phone:grid-cols-[minmax(0,1fr)_auto_auto] phone:py-2.5",
				isMore ? "phone:pt-0" : "not-first:border-t",
				kind === "text" && "items-start",
				isAlone && "grid-cols-[0_minmax(0,1fr)_auto_auto] phone:pt-0",
			)}
		>
			<span
				className={cn(
					"text-ink-quiet text-small phone:col-start-1 phone:row-start-1 phone:text-tiny",
					kind === "text" && "py-2.5 leading-5.5 phone:py-0",
					isMore && "phone:hidden",
					isAlone && "sr-only",
				)}
			>
				{!isMore && label}
			</span>
			<span
				className={cn(
					"col-start-2 py-2.5 leading-5.5 [overflow-wrap:anywhere] phone:col-start-1 phone:py-0",
					isMore || isAlone ? "phone:row-start-1" : "phone:row-start-2",
					kind === "text" && "whitespace-pre-wrap",
					kind === "secret" && isShown && "font-mono",
				)}
			>
				{children ??
					(isHidden ? (
						<span role="img" aria-label={m.ui_hidden()}>
							••••••
						</span>
					) : (
						value
					))}
			</span>
			{kind === "secret" && (
				<IconButton
					label={
						isShown
							? m.vaults_detail_items_detail_action_hide_field({ label })
							: m.vaults_detail_items_detail_action_show_field({ label })
					}
					onClick={() => setIsShown(!isShown)}
					className={cn(sign, "col-start-3 phone:col-start-2")}
				>
					{isShown ? <IconEyeOff /> : <IconEye />}
				</IconButton>
			)}
			{website && (
				<a
					href={website}
					target="_blank"
					rel="noopener noreferrer"
					aria-label={m.share_page_open_website({ website: value })}
					className={cn(
						sign,
						"col-start-3 grid place-items-center rounded-full text-ink-soft transition-colors hover:bg-quiet-strong hover:text-ink phone:col-start-2",
					)}
				>
					<IconArrowUpRight />
				</a>
			)}
			<IconButton
				{...copied}
				label={m.item_copy_step({ label })}
				onClick={() =>
					copy(copies, label, place, kind === "secret" || Boolean(children))
				}
				className={cn(
					sign,
					"group/copy col-start-4 data-copied:text-good phone:col-start-3",
					kind === "text" && "mt-2 phone:mt-0 phone:self-start",
				)}
			>
				<CopySign />
			</IconButton>
			{hint && (
				<p className="col-span-3 col-start-2 -mt-1.5 pb-3 text-pretty text-ink-quiet text-small leading-4.5 phone:col-span-full phone:col-start-1 phone:mt-1 phone:pb-0">
					{hint}
				</p>
			)}
		</div>
	);
}
