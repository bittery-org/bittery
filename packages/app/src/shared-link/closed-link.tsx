import { useI18n } from "@bittery/i18n/react";
import { Button, CopyButton, copyText, toast } from "@bittery/ui";
import {
	IconCircleAlert,
	IconLink,
	IconLockOpen,
	IconMail,
	IconOffline,
	IconRefresh,
	IconRestore,
	IconTimer,
} from "@bittery/ui/icons";
import { SheetMessage, SheetSmallPrint } from "./shared-link-page";

/** Nothing has been asked for yet. It takes this one deliberate click, because it may use the link up. */
export function ClosedLink({
	from,
	opensOnce,
	isOpening,
	onOpen,
}: {
	/** Who sent it, if they say so. */
	from: string | null;
	opensOnce: boolean;
	isOpening: boolean;
	onOpen: () => void;
}) {
	const { m } = useI18n();
	return (
		<SheetMessage
			sign={<IconMail />}
			from={from}
			title={from ? m.share_page_sent_by({ name: from }) : m.share_page_sent()}
		>
			<div
				aria-hidden
				className="my-6 grid w-full gap-2.5 rounded-in bg-well p-4"
			>
				{["w-full", "w-[72%]", "w-[46%]"].map((width) => (
					<i key={width} className={`h-1.5 rounded-full bg-ink/10 ${width}`} />
				))}
			</div>
			{opensOnce && <OpensOnce className="-mt-2 mb-5" />}
			<Button
				variant="main"
				size="wide"
				busy={isOpening && m.share_page_see_busy()}
				onClick={onOpen}
				data-testid="share-reveal-button"
			>
				{m.share_page_see()}
			</Button>
			<SheetSmallPrint>
				{m.share_page_no_account()} {m.share_page_who_can_read()}
			</SheetSmallPrint>
		</SheetMessage>
	);
}

export function OpensOnce({ className = "" }: { className?: string }) {
	const { m } = useI18n();
	return (
		<p
			data-testid="share-opens-once"
			className={`flex w-full gap-2.5 text-left text-ink-soft text-small leading-5 [&_svg]:mt-0.5 [&_svg]:text-symbol ${className}`}
		>
			<IconCircleAlert />
			<span>
				<b className="font-semibold text-ink">{m.share_page_once()}</b>{" "}
				{m.share_page_once_text()}
			</span>
		</p>
	);
}

/** Why a link does not open. */
export type LinkProblem =
	| "expired"
	| "revoked"
	| "used"
	| "cut"
	| "unknown"
	| "broken"
	| "offline"
	| "lost"
	| "disabled"
	| "noMail";

/** What helps then: trying again, or asking for another link. Nothing helps if the end is missing. */
const TRY_AGAIN: readonly LinkProblem[] = ["offline", "lost"];
const ASK: readonly LinkProblem[] = [
	"expired",
	"revoked",
	"used",
	"unknown",
	"broken",
];

export function BrokenLink({
	problem,
	from,
	isTrying,
	onTryAgain,
}: {
	problem: LinkProblem;
	/** Only known while the link still opens. */
	from: string | null;
	isTrying: boolean;
	onTryAgain: () => void;
}) {
	const { m } = useI18n();
	const [Sign, title, text] = {
		expired: [
			IconTimer,
			m.share_page_expired_title(),
			m.share_page_expired_text(),
		],
		revoked: [
			IconRestore,
			m.share_page_revoked_title(),
			m.share_page_revoked_text(),
		],
		used: [IconLockOpen, m.share_page_used_title(), m.share_page_used_text()],
		cut: [IconLink, m.share_page_cut_title(), m.share_page_cut_text()],
		unknown: [
			IconLink,
			m.share_page_unknown_title(),
			m.share_page_unknown_text(),
		],
		broken: [
			IconCircleAlert,
			m.share_page_broken_title(),
			m.share_page_broken_text(),
		],
		offline: [
			IconOffline,
			m.share_page_offline_title(),
			m.share_page_offline_text(),
		],
		lost: [IconOffline, m.share_page_lost_title(), m.share_page_lost_text()],
		disabled: [
			IconLink,
			m.share_page_disabled_title(),
			m.share_page_disabled_text(),
		],
		noMail: [
			IconMail,
			m.share_page_no_mail_title(),
			m.share_page_no_mail_text(),
		],
	}[problem] as [typeof IconLink, string, string];
	return (
		<SheetMessage sign={<Sign />} title={title} text={text}>
			{TRY_AGAIN.includes(problem) && (
				<Button
					variant="main"
					size="wide"
					busy={isTrying && m.outside_waiting()}
					onClick={onTryAgain}
				>
					<IconRefresh />
					{m.outside_silent_retry()}
				</Button>
			)}
			{ASK.includes(problem) && (
				<>
					<p className="mb-4 text-pretty text-ink-soft leading-6">
						{m.share_page_ask_why()}
					</p>
					<CopyButton
						variant="main"
						size="wide"
						place="share-ask"
						onClick={() =>
							void copyText(
								from
									? m.share_page_ask_text_by({
											name: from.split(" ")[0] ?? from,
										})
									: m.share_page_ask_text(),
								{
									isSecret: false,
									place: "share-ask",
									announcement: m.ui_copied(),
								},
							).catch(() => toast.error(m.copy_failed()))
						}
					>
						{m.share_page_ask()}
					</CopyButton>
				</>
			)}
		</SheetMessage>
	);
}
