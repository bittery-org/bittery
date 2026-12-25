import {
	creatableVaults,
	type RuntimeVaultOption,
} from "@bittery/client-runtime/presentation";
import { useRuntimeAccountIdentity } from "@bittery/client-runtime/react";
import { useI18n } from "@bittery/i18n/react";
import {
	Button,
	EmptyPlace,
	FilterTag,
	LoadingRows,
	Problem,
	TagDot,
} from "@bittery/ui";
import {
	IconCircleAlert,
	IconImport,
	IconLock,
	IconPlus,
	IconRefresh,
	IconStar,
} from "@bittery/ui/icons";
import { Link, Navigate, useNavigate, useRouter } from "@tanstack/react-router";
import { type ReactNode, useMemo } from "react";
import { KeepAddress } from "../door/keep-address";
import {
	NothingHereYet,
	OfflineLine,
	useHasNothingYet,
} from "../frame/offline";
import { PhoneFilters } from "../frame/phone-filters";
import { useItemActions } from "../items/item-actions";
import { ItemList } from "../items/item-list";
import { type Item, useItems } from "../items/items-provider";
import { useNoteVaultOpened } from "../items/note-use";
import { usePlatform } from "../platform";
import { InvitationNotices } from "../team/invitation-notices";
import { NewcomersToday } from "../team/newcomers";
import { OwnWait, useOwnWaitWord } from "../team/own-wait";
import { useTeam } from "../team/use-team";
import { firstNameOf, peopleWord } from "../vaults/people";
import { VaultHead } from "../vaults/vault-head";

/** The first page: everything that somebody can open. */
export function AllItemsPage() {
	const { listedItems, unreadable } = useItems();
	const { m } = useI18n();
	return (
		<ItemPage
			title={m.all_items()}
			nothing={<Welcome />}
			notices={
				<>
					<InvitationNotices />
					<KeepAddress />
					<NewcomersToday />
					{listedItems.length > 0 && <OwnWait />}
				</>
			}
		>
			{listedItems.length + unreadable.length > 0 && (
				<ItemList items={listedItems} unreadable={unreadable} where="list" />
			)}
		</ItemPage>
	);
}

export function FavoritesPage() {
	const { m } = useI18n();
	const favorites = useFiltered(({ favorite }) => favorite, "favorites");
	return (
		<ItemPage
			title={m.favorites()}
			nothing={
				<EmptyPlace
					title={m.favorites_none()}
					mark={<IconStar />}
					actions={<ToAllItems />}
				>
					{m.favorites_none_text()}
				</EmptyPlace>
			}
		>
			{favorites.length > 0 && <ItemList items={favorites} where="list" />}
		</ItemPage>
	);
}

/** After a Lock or a reload nobody knows any more which tag it was, and then all Items are there. */
export function TagPage({ tagId }: { tagId: string }) {
	const tag = useItems().tagAddresses.tagOf(tagId);
	return tag === undefined ? (
		<Navigate to="/vaults" replace />
	) : (
		<Tagged key={tag} tag={tag} />
	);
}

function Tagged({ tag }: { tag: string }) {
	const { m } = useI18n();
	const navigate = useNavigate();
	const { tagColor } = useItems();
	const tagged = useFiltered(({ tags }) => tags.includes(tag), tag);
	return (
		<ItemPage
			title={m.tag_named({ tag })}
			notices={
				<div className="mx-inset mt-3 mb-2">
					<FilterTag
						color={tagColor(tag)}
						aria-label={m.filter_remove({ filter: m.tag_named({ tag }) })}
						onClick={() => navigate({ to: "/vaults" })}
					>
						{m.tag_named({ tag })}
					</FilterTag>
				</div>
			}
			nothing={
				<EmptyPlace
					title={m.tag_none({ tag })}
					mark={<TagDot color={tagColor(tag)} />}
					actions={<ToAllItems />}
				>
					{m.tag_none_text()}
				</EmptyPlace>
			}
		>
			{tagged.length > 0 && <ItemList items={tagged} where="list" hasFilter />}
		</ItemPage>
	);
}

export function VaultPage({ vaultId }: { vaultId: string }) {
	const { m } = useI18n();
	const { vaultById, unreadable: allUnreadable } = useItems();
	const { create } = useItemActions();
	const vault = vaultById.get(vaultId);
	useNoteVaultOpened(vault);
	const items = useFiltered((item) => item.vaultId === vaultId, vaultId);
	const unreadable = allUnreadable.filter((item) => item.vaultId === vaultId);
	// Not one Item of it opens, so it is the key that is missing here.
	const isClosed = items.length === 0 && unreadable.length > 0;
	return (
		<ItemPage
			title={vault?.name ?? m.vault()}
			notices={
				vault && <VaultHead key={vaultId} vault={vault} isClosed={isClosed} />
			}
			nothing={
				isClosed ? null : vault ? (
					<EmptyPlace
						title={m.vault_empty()}
						sign={vault.writable && <IconPlus />}
						actions={
							vault.writable && (
								<Button variant="main" size="big" onClick={() => create()}>
									<IconPlus />
									{m.item_first_login()}
								</Button>
							)
						}
					>
						<WhoSeesIt vault={vault} />
					</EmptyPlace>
				) : (
					<Problem sign={<IconLock />} title={m.vault_missing()}>
						{m.vault_missing_text()}
					</Problem>
				)
			}
		>
			{items.length > 0 && (
				<ItemList items={items} unreadable={unreadable} where="vault" />
			)}
		</ItemPage>
	);
}

/** Only looks at every Item again when one of them has changed or somebody goes elsewhere. */
function useFiltered(belongs: (item: Item) => boolean, key: string): Item[] {
	const { listedItems } = useItems();
	// biome-ignore lint/correctness/useExhaustiveDependencies: `key` says what `belongs` looks for
	return useMemo(() => listedItems.filter(belongs), [listedItems, key]);
}

/** What every page with Items has: the ways in on the phone, and what stands there without a list. */
function ItemPage({
	title,
	notices,
	nothing,
	children,
}: {
	/** For a screen reader. Everybody else sees it in the column. */
	title: string;
	notices?: ReactNode;
	nothing: ReactNode;
	children: ReactNode;
}) {
	const { state } = useItems();
	const hasNothingYet = useHasNothingYet();
	if (hasNothingYet)
		return (
			<>
				<h1 className="sr-only">{title}</h1>
				<NothingHereYet />
			</>
		);
	return (
		<>
			<PhoneFilters />
			<OfflineLine />
			{!notices && <h1 className="sr-only">{title}</h1>}
			{state === "ready" ? (
				<>
					{notices}
					{children ? (
						<>
							{children}
							<RestLinks />
						</>
					) : (
						nothing
					)}
				</>
			) : (
				<NoItemsYet />
			)}
		</>
	);
}

/** What stands at the end of the left column, where there is no room for one. */
function RestLinks() {
	const { m } = useI18n();
	const look = "rounded-in font-quiet transition-colors hover:text-ink";
	return (
		<nav
			aria-label={m.nav_more()}
			className="flex flex-wrap gap-4 whitespace-nowrap px-inset py-4 text-ink-quiet text-small columns:hidden"
		>
			<Link to="/vaults/trash" className={look}>
				{m.trash()}
			</Link>
			<Link to="/vaults/links" className={look}>
				{m.item_share_history()}
			</Link>
		</nav>
	);
}

/** Core has no Items to show. A locked Account must never look like an empty one. */
function NoItemsYet() {
	const { m } = useI18n();
	const { state } = useItems();
	const { onLogOut } = usePlatform();
	const navigate = useNavigate();
	const router = useRouter();
	if (state === "loading")
		return (
			// The line with the order comes with the Items, and then no row jumps.
			<div className="mt-10.5 phone:mt-11.5">
				<LoadingRows label={m.items_loading()} />
			</div>
		);
	if (state === "unavailable")
		return (
			<Problem
				sign={<IconCircleAlert />}
				title={m.vaults_unavailable_title()}
				testId="vault-items-state"
				actions={
					<>
						<Button size="big" onClick={() => location.reload()}>
							<IconRefresh />
							{m.try_again()}
						</Button>
						<Button size="big" onClick={onLogOut}>
							{m.sign_in_again()}
						</Button>
					</>
				}
			>
				{m.vaults_unavailable_description()}
			</Problem>
		);
	const isLocked = state === "locked";
	return (
		<Problem
			sign={<IconLock />}
			title={isLocked ? m.vaults_locked_title() : m.vaults_signed_out_title()}
			testId="vault-items-state"
			actions={
				<Button
					variant="main"
					size="big"
					data-testid="vault-unlock-button"
					onClick={() =>
						navigate({
							to: "/login",
							search: { redirect: router.state.location.href },
						})
					}
				>
					{isLocked
						? m.vaults_locked_action_unlock()
						: m.vaults_signed_out_action_sign_in()}
				</Button>
			}
		>
			{isLocked
				? m.vaults_locked_description()
				: m.vaults_signed_out_description()}
		</Problem>
	);
}

function WhoSeesIt({ vault }: { vault: RuntimeVaultOption }) {
	const { m } = useI18n();
	const others = vault.members
		.filter(({ isYou }) => !isYou)
		.map(({ name }) => firstNameOf(name));
	if (others.length === 0) return m.vault_empty_only_you();
	const people = peopleWord(others, 3);
	return others.length === 1
		? m.vault_empty_one_other({ people })
		: m.vault_empty_others({ people });
}

/** The very first look at Bittery. */
function Welcome() {
	const { m } = useI18n();
	const me = useRuntimeAccountIdentity();
	const { vaults } = useItems();
	const { create } = useItemActions();
	const team = useTeam().data;
	const waiting = useOwnWaitWord();
	// Somebody else has to give them their first Vault.
	const isGuest =
		team !== undefined &&
		team.team?.userRole !== "owner" &&
		team.members.length > 1 &&
		vaults.every(({ role }) => role === "owner");
	return (
		<EmptyPlace
			isWelcome
			title={
				me?.name ? m.welcome_named({ name: firstNameOf(me.name) }) : m.welcome()
			}
			sign={<IconPlus />}
			actions={
				<>
					{creatableVaults(vaults).length > 0 && (
						<Button
							variant={isGuest ? "normal" : "main"}
							size="big"
							onClick={() => create()}
						>
							<IconPlus />
							{m.item_first()}
						</Button>
					)}
					<Button
						size="big"
						render={<Link to="/settings" search={{ setting: "import" }} />}
					>
						<IconImport />
						{m.import_items()}
					</Button>
				</>
			}
		>
			{waiting ?? (isGuest ? m.welcome_guest_text() : m.welcome_text())}
		</EmptyPlace>
	);
}

function ToAllItems() {
	const { m } = useI18n();
	return (
		<Button size="big" render={<Link to="/vaults" />}>
			{m.all_items()}
		</Button>
	);
}
