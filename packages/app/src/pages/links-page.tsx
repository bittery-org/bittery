import { errorText, serverReadKey } from "@bittery/client-runtime/presentation";
import type { OwnShareLink } from "@bittery/client-runtime/protocol";
import {
	OWN_SHARE_LINKS_RESOURCE,
	useRuntimeOwnShareLinks,
	useRuntimeRevokeShareLink,
} from "@bittery/client-runtime/react";
import { useI18n } from "@bittery/i18n/react";
import {
	Button,
	LoadingRows,
	Problem,
	QuietPlace,
	Row,
	Tile,
} from "@bittery/ui";
import { IconLink, IconOffline, IconRefresh } from "@bittery/ui/icons";
import { useQueryClient } from "@tanstack/react-query";
import { ItemTile } from "../items/item-tile";
import { useItems } from "../items/items-provider";
import { useRevoke } from "../sharing/revoke-question";
import { openedWord, validityOf, whoMay } from "../sharing/share-moment";
import { AsideRows, AsideTitle, asideColumns } from "./aside-page";

/** Every link that this person has made and that still opens something, over all Vaults. */
export function LinksPage() {
	const { m } = useI18n();
	return (
		<>
			<AsideTitle title={m.item_share_history()} />
			<OpenLinks />
		</>
	);
}

function OpenLinks() {
	const { m } = useI18n();
	const queryClient = useQueryClient();
	const links = useRuntimeOwnShareLinks();
	const revokeLink = useRuntimeRevokeShareLink();
	const { askToRevoke, question } = useRevoke(
		({ itemId, link }: OwnShareLink) =>
			revokeLink.mutateAsync({ itemId, linkId: link.id }),
	);
	if (links.status === "locked" || links.status === "loading")
		return <LoadingRows label={m.share_links_loading()} />;
	if (links.status !== "ready")
		return (
			<Problem
				sign={<IconOffline />}
				title={m.links_not_here()}
				testId="links-problem"
				actions={
					<Button
						size="big"
						onClick={() =>
							void queryClient.invalidateQueries({
								queryKey: serverReadKey(OWN_SHARE_LINKS_RESOURCE),
							})
						}
					>
						<IconRefresh />
						{m.try_again()}
					</Button>
				}
			>
				{links.status === "offline"
					? m.share_links_failed()
					: errorText(links.error)}
			</Problem>
		);
	return (
		<>
			{links.data.length === 0 ? (
				<QuietPlace sign={<IconLink />}>{m.links_nothing()}</QuietPlace>
			) : (
				<AsideRows
					title={m.item_share_history()}
					lead={m.share_links_intro()}
					className="[--spacing-row:3.25rem] phone:[--spacing-row:5.75rem]"
				>
					{links.data.map((each) => (
						<LinkRow
							key={each.link.id}
							{...each}
							onRevoke={(title) => askToRevoke(each, title)}
						/>
					))}
				</AsideRows>
			)}
			{question}
		</>
	);
}

function LinkRow({
	itemId,
	item: name,
	link,
	onRevoke,
}: OwnShareLink & { onRevoke: (title: string) => void }) {
	const { m } = useI18n();
	const { items, trashedItems } = useItems();
	const item = [...items, ...trashedItems].find(({ id }) => id === itemId);
	const title = name ? name.title || m.untitled() : m.links_item_away();
	return (
		<Row
			id={link.id}
			testId="own-link-row"
			picture={
				item ? (
					<ItemTile item={item} />
				) : (
					<Tile name={title} sign={<IconLink />} />
				)
			}
			title={
				<>
					{title}
					{name && (
						<span className="font-normal text-ink-quiet phone:hidden">
							{" "}
							{m.trash_in({ vault: name.vaultName })}
						</span>
					)}
				</>
			}
			titleText={title}
			columns={asideColumns}
			// Below the button there is room for the last line up to the edge.
			className="phone:[&_[data-returns]]:col-end-[-1]"
			detail={
				<>
					<span className="hidden truncate pr-24 text-ink leading-4.5 phone:block">
						{name?.vaultName}
					</span>
					<span className="block truncate leading-4.5 phone:pr-24">
						{whoMay(link)}
					</span>
					<span className="block truncate text-ink-quiet text-tiny leading-4 phone:leading-4.5">
						{[
							validityOf(link),
							openedWord(link.accessCount),
							link.isOneTimeUse && m.share_once_word(),
						]
							.filter(Boolean)
							.join(", ")}
					</span>
				</>
			}
			actions={
				<Button
					variant="quiet"
					aria-label={m.share_revoke_named({ title })}
					onClick={() => onRevoke(title)}
					data-testid="share-revoke-button"
					className="relative justify-self-end phone:col-start-3 phone:row-start-1 phone:h-11"
				>
					{m.share_revoke()}
				</Button>
			}
		/>
	);
}
