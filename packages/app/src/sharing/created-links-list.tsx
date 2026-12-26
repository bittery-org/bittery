import { useI18n } from "@bittery/i18n/react";
import {
	Button,
	CopyButton,
	cn,
	copyText,
	Line,
	Lines,
	Spinner,
} from "@bittery/ui";
import { IconCheck, IconCircleAlert, IconMail } from "@bittery/ui/icons";
import { useLeave } from "../frame/leaving";
import { useToast } from "../frame/messages";
import type { Item } from "../items/items-provider";
import { type CreatedShare, isOutdated, useCreatedLinks } from "./created-link";

/** One link for each person. They stand here once, and each of them goes to somebody else. */
export function CreatedLinksList({
	item,
	share,
}: {
	item: Item;
	share: CreatedShare;
}) {
	const { m } = useI18n();
	const toast = useToast();
	const leave = useLeave();
	const { markCopied, retry, shareAnew } = useCreatedLinks();
	const { links } = share;
	const isMaking = links.some(({ made, problem }) => !made && !problem);
	const hasChanged = isOutdated(share, item);
	const made = links.flatMap(({ email, made }) =>
		made && email ? [{ email, url: made.url }] : [],
	);
	const copy = async (
		some: typeof made,
		text: string,
		place: string,
		name: string,
	) => {
		try {
			await copyText(text, {
				place,
				isSecret: true,
				announcement: m.item_copied_secret({ label: name }),
			});
			markCopied(
				item,
				some.map(({ email }) => email),
			);
		} catch {
			toast.error(m.copy_failed());
		}
	};
	return (
		<div className="-mx-inset mb-1 rounded-in bg-well shadow-well phone:mx-0">
			<div className="flex items-center justify-between gap-4 py-2.5 pr-3 pl-inset phone:flex-col phone:items-stretch phone:px-4 phone:pt-3.5">
				<p className="text-pretty text-ink-quiet text-small">
					{m.share_links_only_now()}
				</p>
				<CopyButton
					place={`${item.id}:links`}
					variant="main"
					size="big"
					data-first-focus=""
					data-testid="share-copy-all-button"
					disabled={isMaking}
					onClick={() =>
						void copy(
							made,
							made.map(({ email, url }) => `${email} ${url}`).join("\n"),
							`${item.id}:links`,
							m.item_share_history(),
						)
					}
					className="shrink-0 phone:h-12 phone:text-row"
				>
					{m.share_copy_all()}
				</CopyButton>
			</div>
			<Lines
				aria-label={m.item_share_history()}
				className="max-h-[min(22rem,45dvh)] overflow-y-auto border-t px-inset phone:max-h-none phone:px-4 phone:pr-3 phone:pb-1 phone:[&>li>div]:min-h-15"
			>
				{links.map(({ email, made, problem, isCopied }) =>
					email === null ? null : (
						<Line
							key={email}
							data-testid="created-link"
							data-copied={isCopied || undefined}
							// Next to the reason a button leaves no room for the address on the phone.
							className={cn(
								problem &&
									"phone:[&>div>button]:mb-2.5 phone:[&>div>button]:h-11 phone:[&>div>button]:basis-full phone:[&>div]:flex-wrap phone:[&>div]:gap-y-1",
							)}
							picture={
								problem ? (
									<IconCircleAlert className="text-danger-ink!" />
								) : isCopied ? (
									<span
										role="img"
										aria-label={m.share_is_copied()}
										title={m.share_is_copied()}
									>
										<IconCheck className="text-good" />
									</span>
								) : (
									<IconMail />
								)
							}
							title={<span title={email}>{email}</span>}
							detail={
								problem && (
									<span className="text-danger-ink">
										{problem} {hasChanged && m.share_item_changed()}
									</span>
								)
							}
							end={
								made ? (
									<CopyButton
										place={`${item.id}:link:${email}`}
										aria-label={m.share_copy_for({ email })}
										// The address needs the room on the phone.
										className="phone:size-11 phone:px-0 phone:[&>span:nth-child(2)]:hidden"
										data-testid="share-copy-button"
										onClick={() =>
											void copy(
												[{ email, url: made.url }],
												made.url,
												`${item.id}:link:${email}`,
												m.share_link(),
											)
										}
									>
										{m.share_copy()}
									</CopyButton>
								) : problem ? (
									hasChanged ? (
										<Button
											disabled={isMaking}
											onClick={() => leave(() => shareAnew(item))}
										>
											{m.share_anew()}
										</Button>
									) : (
										<Button onClick={() => void retry(item, email)}>
											{m.share_again()}
										</Button>
									)
								) : (
									<span
										role="status"
										className="grid size-7 place-items-center"
									>
										<Spinner />
										<span className="sr-only">{m.share_creating()}</span>
									</span>
								)
							}
						/>
					),
				)}
			</Lines>
		</div>
	);
}
