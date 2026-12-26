import { useI18n } from "@bittery/i18n/react";
import { Chooser, cn, TagDot } from "@bittery/ui";
import {
	IconClock,
	IconLayers,
	IconLink,
	IconPlus,
	IconSearch,
	IconStar,
	IconTrash,
} from "@bittery/ui/icons";
import {
	Link,
	type LinkProps,
	useNavigate,
	useParams,
} from "@tanstack/react-router";
import { type ReactNode, useSyncExternalStore } from "react";
import { useItems } from "../items/items-provider";
import { tagChoices } from "../items/tag-choices";
import { MOST_RECENT, VaultSign, vaultChoices } from "../vaults/vault-look";
import { useFrame } from "./frame-context";

const line =
	"flex h-8 w-full min-w-0 items-center gap-2.5 rounded-full border-transparent border-y bg-clip-padding px-2.5 text-ink-soft transition-colors hover:bg-hover hover:text-ink data-popup-open:bg-quiet-strong data-popup-open:text-ink focus-visible:-outline-offset-2 aria-[current]:bg-quiet-strong aria-[current]:bg-clip-border aria-[current]:font-strong aria-[current]:text-ink [&>.lucide]:-mx-[0.03125rem] [&>.lucide]:text-ink-quiet aria-[current]:[&>.lucide]:text-ink in-data-searching:bg-transparent! in-data-searching:font-normal! in-data-searching:text-ink-soft! in-data-searching:[&>.lucide]:text-ink-quiet!";

/** What is done and not opened. It stays quiet beside the names, also while somebody searches. */
const quiet = "text-ink-quiet in-data-searching:text-ink-quiet!";

/** Vaults and tags, on every page, so that nothing moves when somebody changes it. */
export function VaultColumn({ isSearching }: { isSearching: boolean }) {
	const { m } = useI18n();
	const { newVault } = useFrame();
	const { state } = useItems();
	return (
		<aside
			data-searching={isSearching || undefined}
			className="app-column steps-back"
		>
			<nav aria-label={m.vaults()} className="pt-1.5">
				<ColumnLink to="/vaults" sign={<IconLayers />}>
					{m.all_items()}
				</ColumnLink>
				<ColumnLink to="/vaults/favorites" sign={<IconStar />}>
					{m.favorites()}
				</ColumnLink>
				{state === "ready" ? <Vaults /> : <Heading>{m.vaults()}</Heading>}
				<button
					type="button"
					onClick={newVault}
					data-testid="new-vault-button"
					className={cn(line, quiet)}
				>
					<IconPlus />
					{m.vault_new()}
				</button>
			</nav>
			{state === "ready" && <Tags />}
			<nav aria-label={m.nav_more()} className="mt-7">
				<ColumnLink to="/vaults/links" sign={<IconLink />}>
					{m.item_share_history()}
				</ColumnLink>
				<ColumnLink to="/vaults/trash" sign={<IconTrash />}>
					{m.trash()}
				</ColumnLink>
			</nav>
		</aside>
	);
}

function Vaults() {
	const { m } = useI18n();
	const navigate = useNavigate();
	const { sortedVaults, recentVaultIds, tags } = useItems();
	const { vaultId } = useParams({ strict: false }) as { vaultId?: string };
	const room = useRoom();
	const free = room - Math.min(tags.length, 3) - 1;
	const doFit = sortedVaults.length <= Math.max(4, free);
	const first = new Set([
		...recentVaultIds,
		...sortedVaults.map(({ id }) => id),
	]);
	const fewIds = [...first].slice(0, Math.max(4, Math.min(7, free - 1)));
	const few = sortedVaults.filter(({ id }) => fewIds.includes(id));
	const current = sortedVaults.find(({ id }) => id === vaultId);
	// The Vault somebody is in always stands here, whichever others there is room for.
	const shown = doFit
		? sortedVaults
		: current && !few.includes(current)
			? [...few.slice(0, -1), current]
			: few;
	return (
		<>
			<Heading>
				{doFit || recentVaultIds.length === 0 ? m.vaults() : m.used_last()}
			</Heading>
			{shown.map((vault) => (
				<ColumnLink
					key={vault.id}
					to="/vaults/$vaultId"
					params={{ vaultId: vault.id }}
					sign={<VaultSign vault={vault} className="size-3.75" />}
					data-testid="vault-nav-link"
					data-vault-id={vault.id}
					data-vault-name={vault.name}
					isWaiting={vault.isWaiting}
				>
					{vault.name}
				</ColumnLink>
			))}
			{!doFit && (
				<Chooser
					title={m.vault_open()}
					ask={m.vault_find()}
					options={vaultChoices(sortedVaults)}
					first={recentVaultIds.slice(0, MOST_RECENT)}
					value={vaultId ?? null}
					onChoose={(id) =>
						navigate({ to: "/vaults/$vaultId", params: { vaultId: id } })
					}
					side="right"
					trigger={
						<button type="button" className={cn(line, quiet)}>
							<IconSearch />
							{m.vaults_all()}
						</button>
					}
				/>
			)}
		</>
	);
}

const MOST_TAGS = 6;

function Tags() {
	const { m } = useI18n();
	const navigate = useNavigate();
	const { tags, tagColor, tagAddresses, sortedVaults } = useItems();
	const { tagId } = useParams({ strict: false }) as { tagId?: string };
	const current = tagAddresses.tagOf(tagId);
	const room = useRoom() - Math.min(sortedVaults.length, 7) - 2;
	const most = Math.max(3, Math.min(MOST_TAGS, room));
	if (tags.length === 0) return null;
	const often = tags.length <= most ? [...tags] : tags.slice(0, most - 1);
	if (current && tags.includes(current) && !often.includes(current))
		often[often.length - 1] = current;
	return (
		<nav aria-label={m.tags()} className="mt-7">
			<Heading isFirst>{m.tags()}</Heading>
			{often
				.sort((a, b) => a.localeCompare(b))
				.map((tag) => (
					<ColumnLink
						key={tag}
						to="/vaults/tag/$tagId"
						params={{ tagId: tagAddresses.wordFor(tag) }}
						sign={
							<TagDot
								color={tagColor(tag)}
								className="loses-color mx-[0.21875rem]"
							/>
						}
						data-testid="tag-filter"
						data-tag-name={tag}
					>
						{tag}
					</ColumnLink>
				))}
			{often.length < tags.length && (
				<Chooser
					title={m.tag_choose()}
					ask={m.tag_find()}
					options={tagChoices(tags, tagColor)}
					first={tags.slice(0, 5)}
					firstLabel={m.used_often()}
					value={current ?? null}
					onChoose={(tag) =>
						navigate({
							to: "/vaults/tag/$tagId",
							params: { tagId: tagAddresses.wordFor(tag) },
						})
					}
					side="right"
					trigger={
						<button type="button" className={cn(line, quiet)}>
							<IconSearch />
							{m.tags_all()}
						</button>
					}
				/>
			)}
		</nav>
	);
}

function ColumnLink({
	sign,
	isWaiting = false,
	children,
	...link
}: LinkProps & {
	sign: ReactNode;
	/** The Server does not have it yet. */
	isWaiting?: boolean;
	children: string;
	[data: `data-${string}`]: string;
}) {
	const { m } = useI18n();
	return (
		<Link
			{...link}
			activeOptions={{ exact: true, includeSearch: false }}
			title={children}
			className={line}
		>
			{sign}
			<span className="truncate">{children}</span>
			{isWaiting && (
				<IconClock
					role="img"
					aria-label={m.vaults_detail_items_status_pending()}
					className="size-3 shrink-0 text-ink-quiet"
				/>
			)}
		</Link>
	);
}

const Heading = ({
	isFirst = false,
	children,
}: {
	isFirst?: boolean;
	children: string;
}) => (
	<h2
		className={cn(
			"mt-7 mb-1.5 px-2.5 font-medium text-ink-quiet text-tiny leading-5 tracking-normal",
			isFirst && "mt-0",
		)}
	>
		{children}
	</h2>
);

/** What always stands in the column, in pixels: the rest is for Vaults and tags, 32 each. */
const ALWAYS_THERE = 392;

/** How many lines there is room for in this window. */
function useRoom(): number {
	return useSyncExternalStore(
		(changed) => {
			addEventListener("resize", changed);
			return () => removeEventListener("resize", changed);
		},
		() => Math.floor((innerHeight - ALWAYS_THERE) / 32),
		() => 8,
	);
}
