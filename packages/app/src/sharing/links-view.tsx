import { errorText, isCancelled } from "@bittery/client-runtime/presentation";
import type {
	ShareAccessLog,
	ShareLinkSummary,
} from "@bittery/client-runtime/protocol";
import { formatDate } from "@bittery/i18n/format/browser";
import { useI18n } from "@bittery/i18n/react";
import { Button, cn, Line, Lines, Spinner } from "@bittery/ui";
import { IconChevronDown, IconLink } from "@bittery/ui/icons";
import { useState } from "react";
import { useToast } from "../frame/messages";
import { useItemActions } from "../items/item-actions";
import type { Item } from "../items/items-provider";
import { useDesktopServer } from "../platform";
import { useRuntimeShareHistory } from "../runtime/use-runtime-share-history";
import { useRevoke } from "./revoke-question";
import { openedWord, validityOf, whoMay } from "./share-moment";

/** Every link that somebody has made for an Item: who may open it, how long, and who did. */
export function LinksView({ item }: { item: Item }) {
	const { m } = useI18n();
	const { show } = useItemActions();
	const history = useRuntimeShareHistory(item.accountId, item.id, true);
	const { askToRevoke, question } = useRevoke(({ id }: ShareLinkSummary) =>
		history.revoke(id),
	);
	const newLink = useDesktopServer() ? (
		<p role="status">{m.private_links_unavailable()}</p>
	) : (
		<Button onClick={() => show("share", item)} data-first-focus="">
			<IconLink />
			{m.share_new_link()}
		</Button>
	);
	return (
		<div data-testid="links-view">
			{history.failed ? (
				<div role="alert" className="py-1">
					<p className="mb-3 text-pretty text-ink-soft">
						{m.share_links_failed()}
					</p>
					<Button onClick={history.retry} data-first-focus="">
						{m.try_again()}
					</Button>
				</div>
			) : history.isLoading ? (
				<p role="status" className="flex h-13 items-center gap-3 text-ink-soft">
					<Spinner />
					{m.share_links_loading()}
				</p>
			) : (
				<>
					<p className="mb-1 max-w-xl text-pretty text-ink-soft">
						{history.links.length > 0
							? m.share_links_intro()
							: m.share_links_none()}
					</p>
					<Lines>
						{history.links.map((link) => (
							<LinkLine
								key={link.id}
								link={link}
								onRevoke={() => askToRevoke(link, item.title)}
								loadAccesses={history.loadAccessLogs}
							/>
						))}
					</Lines>
					<div className="pt-3">{newLink}</div>
				</>
			)}
			{question}
		</div>
	);
}

function LinkLine({
	link,
	onRevoke,
	loadAccesses,
}: {
	link: ShareLinkSummary;
	onRevoke: () => void;
	loadAccesses: (linkId: string) => Promise<readonly ShareAccessLog[]>;
}) {
	const { m } = useI18n();
	const toast = useToast();
	const [accesses, setAccesses] = useState<
		readonly ShareAccessLog[] | "loading" | null
	>(null);
	const isActive = link.status === "active";
	const toggle = async () => {
		if (accesses) return setAccesses(null);
		setAccesses("loading");
		try {
			setAccesses(await loadAccesses(link.id));
		} catch (error) {
			if (!isCancelled(error)) toast.error(errorText(error));
			setAccesses(null);
		}
	};
	return (
		<Line
			data-testid="share-link-line"
			className={cn(
				"phone:[&>div]:flex-wrap phone:[&>div]:gap-y-0 phone:[&>div>div]:min-w-full",
				!isActive && "text-ink-soft",
			)}
			title={whoMay(link)}
			detail={[
				validityOf(link),
				openedWord(link.accessCount),
				link.isOneTimeUse && m.share_once_word(),
				m.share_made_on({ date: dayAndTime(link.createdAt) }),
			]
				.filter(Boolean)
				.join(", ")}
			end={
				<span className="flex shrink-0 phone:-ml-2 phone:w-full phone:pb-1.5">
					<Button
						variant="quiet"
						aria-expanded={accesses !== null}
						onClick={() => void toggle()}
						data-testid="share-accesses-button"
						className="font-quiet phone:px-2"
					>
						{m.share_accesses()}
						<IconChevronDown
							className={cn(
								"size-3.5 transition-transform",
								accesses && "rotate-180",
							)}
						/>
					</Button>
					{isActive && (
						<Button
							variant="quiet"
							onClick={onRevoke}
							data-testid="share-revoke-button"
							className="-mr-3 phone:mr-0 phone:px-2"
						>
							{m.share_revoke()}
						</Button>
					)}
				</span>
			}
		>
			{accesses && (
				<ul className="mb-3 grid gap-1.5 rounded-in bg-quiet px-4 py-3 text-ink-soft text-small">
					{accesses === "loading" ? (
						<li className="flex items-center gap-2.5">
							<Spinner />
							{m.share_accesses_loading()}
						</li>
					) : accesses.length === 0 ? (
						<li>{m.share_accesses_none()}</li>
					) : (
						accesses.map((access) => (
							<li key={access.id} data-testid="share-access">
								<b
									className={cn(
										"font-medium",
										access.success ? "text-ink" : "text-danger-ink",
									)}
								>
									{access.success
										? m.share_access_ok()
										: access.tries > 1
											? m.share_access_no_often({ count: access.tries })
											: m.share_access_no()}
								</b>{" "}
								{[dayAndTime(access.accessedAt), access.accessedByEmail]
									.filter(Boolean)
									.join(", ")}
							</li>
						))
					)}
				</ul>
			)}
		</Line>
	);
}

const dayAndTime = (moment: string) =>
	formatDate(new Date(moment), { dateStyle: "medium", timeStyle: "short" });
