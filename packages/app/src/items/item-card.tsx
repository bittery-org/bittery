import { useRuntimeClient } from "@bittery/client-runtime/react";
import { useI18n } from "@bittery/i18n/react";
import {
	Button,
	cn,
	IconButton,
	Menu,
	MenuContent,
	MenuItem,
	MenuSeparator,
	MenuTrigger,
	type RowCard,
	Tag,
} from "@bittery/ui";
import {
	IconArrowUpRight,
	IconDuplicate,
	IconEllipsis,
	IconFolderInput,
	IconLink,
	IconPencil,
	IconShare,
	IconStar,
	IconTrash,
} from "@bittery/ui/icons";
import { useNavigate } from "@tanstack/react-router";
import { useRef, useState } from "react";
import { LinksView } from "../sharing/links-view";
import { ShareView } from "../sharing/share-view";
import { peopleCount } from "../vaults/people";
import { VaultSign } from "../vaults/vault-look";
import { EditView } from "./edit-view";
import { type CardView, useItemActions } from "./item-actions";
import { kindName } from "./item-kind";
import { ItemValues } from "./item-values";
import { type Item, useItems } from "./items-provider";
import { MoveChooser } from "./move-chooser";
import { noteItemUsed } from "./note-use";
import { useOpenItem } from "./open-item";
import { MainValue, SignInSteps } from "./sign-in-steps";
import { inOrder } from "./tag-choices";
import { longDate } from "./time-word";
import { UnsavedItemBar } from "./unsaved-item-bar";
import { VersionQuestion } from "./version-question";
import { websiteOf } from "./website";

/** The open Item of a list, and what its row shows then. */
export function useItemCards() {
	const { m } = useI18n();
	const { openId, open, close } = useOpenItem();
	const { view, closeView } = useItemActions();
	const onClose = view ? closeView : close;
	return {
		openId,
		view,
		open,
		close: onClose,
		cardOf: (item: Item): RowCard | null =>
			item.id !== openId
				? null
				: view
					? {
							under: viewName[view](m),
							content: <CardContent item={item} view={view} />,
							onClose,
							backWord: view === "edit" ? m.cancel() : undefined,
							testId: "item-card",
						}
					: {
							under: <ItemUnder item={item} />,
							tools: item.unsaved ? undefined : <Tools item={item} />,
							content: <Content item={item} />,
							onClose,
							testId: "item-card",
						},
	};
}

const viewName: Record<
	CardView,
	(m: ReturnType<typeof useI18n>["m"]) => string
> = {
	edit: (m) => m.item_edit(),
	share: (m) => m.item_share_with_link(),
	links: (m) => m.item_share_history(),
};

function CardContent({ item, view }: { item: Item; view: CardView }) {
	switch (view) {
		case "edit":
			return <EditView item={item} />;
		case "share":
			return <ShareView item={item} />;
		case "links":
			return <LinksView item={item} />;
	}
}

/** Below the name in an open card: where it belongs to, and who sees it. */
export function ItemUnder({ item }: { item: Item }) {
	const { m } = useI18n();
	const runtime = useRuntimeClient();
	const vault = useItems().vaultById.get(item.vaultId);
	const website = websiteOf(item);
	return (
		<>
			{website ? (
				<a
					href={website.href}
					target="_blank"
					rel="noreferrer noopener"
					onClick={() => noteItemUsed(runtime, item)}
					aria-label={m.item_open_website({ website: website.name })}
					className="inline-flex items-center gap-1 rounded-in font-quiet text-ink-soft hover:text-ink [&_svg]:size-3.5 [&_svg]:text-ink-quiet"
				>
					{website.name}
					<IconArrowUpRight />
				</a>
			) : (
				<span>{kindName[item.category](m)}</span>
			)}
			{vault && (
				<span className="inline-flex items-center gap-1.5">
					<VaultSign vault={vault} className="size-3.5" />
					{vault.name}
					{peopleCount(vault) > 1 && (
						<span className="before:content-['·_']">
							{m.vault_people({ count: peopleCount(vault) })}
						</span>
					)}
				</span>
			)}
		</>
	);
}

function Tools({ item }: { item: Item }) {
	const { m } = useI18n();
	const actions = useItemActions();
	const canWrite = actions.canWrite(item);
	const wordButton = "px-2 phone:size-tap phone:px-0 phone:[&>span]:sr-only";
	return (
		<>
			<IconButton
				label={item.favorite ? m.item_favorite_remove() : m.item_favorite_add()}
				aria-pressed={item.favorite}
				onClick={() => actions.toggleFavorite(item)}
				data-testid="item-favorite-button"
			>
				<IconStar />
			</IconButton>
			<Button
				variant="quiet"
				onClick={() => actions.show("share", item)}
				data-opens="share"
				data-testid="item-share-button"
				className={wordButton}
			>
				<IconShare />
				<span>{m.item_share()}</span>
			</Button>
			{canWrite && (
				<Button
					variant="quiet"
					onClick={() => actions.show("edit", item)}
					data-opens="edit"
					data-testid="item-edit-button"
					className={wordButton}
				>
					<IconPencil />
					<span>{m.item_edit()}</span>
				</Button>
			)}
			<MoreActions item={item} canWrite={canWrite} />
		</>
	);
}

function MoreActions({ item, canWrite }: { item: Item; canWrite: boolean }) {
	const { m } = useI18n();
	const actions = useItemActions();
	const button = useRef<HTMLButtonElement>(null);
	const [isMoving, setIsMoving] = useState(false);
	return (
		<>
			<Menu>
				<MenuTrigger
					render={
						<IconButton
							ref={button}
							label={m.item_more()}
							data-opens="links"
							data-testid="item-menu-button"
							className={cn(isMoving && "bg-quiet-strong text-ink")}
						>
							<IconEllipsis />
						</IconButton>
					}
				/>
				<MenuContent>
					{canWrite && (
						<>
							<MenuItem
								onClick={() => setIsMoving(true)}
								data-testid="item-move-button"
							>
								<IconFolderInput />
								{m.item_move()}
							</MenuItem>
							<MenuItem onClick={() => actions.duplicate(item)}>
								<IconDuplicate />
								{m.item_duplicate()}
							</MenuItem>
						</>
					)}
					<MenuItem onClick={() => actions.show("links", item)}>
						<IconLink />
						{m.item_share_history()}
					</MenuItem>
					{canWrite && (
						<>
							<MenuSeparator />
							<MenuItem
								isDangerous
								onClick={() => actions.trash(item)}
								data-testid="item-delete-button"
							>
								<IconTrash />
								{m.item_delete()}
							</MenuItem>
						</>
					)}
				</MenuContent>
			</Menu>
			<MoveChooser
				item={item}
				isOpen={isMoving}
				onChange={setIsMoving}
				at={button}
			/>
		</>
	);
}

/** Notes, codes and addresses are one thing. A login and a card are what a form asks for step by step. */
const HAS_STEPS = new Set<Item["category"]>(["login", "credit-card"]);

function Content({ item }: { item: Item }) {
	const { m } = useI18n();
	const { canWrite, show } = useItemActions();
	// Only until the card closes: the next one starts hidden again.
	const [isShown, setIsShown] = useState(false);
	const shown = { isShown, onToggleShown: () => setIsShown(!isShown) };
	return (
		<>
			{item.unsaved && (
				<UnsavedItemBar accountId={item.accountId} mark={item.unsaved} />
			)}
			{item.ownVersion && <VersionQuestion item={item} {...shown} />}
			{item.runtimeStatus === "pending" && (
				<p
					className="mb-2 text-ink-soft text-small"
					data-testid="item-detail-status-pending"
				>
					{m.vaults_detail_items_status_pending()}
				</p>
			)}
			{HAS_STEPS.has(item.category) ? (
				<SignInSteps
					item={item}
					onAddPassword={canWrite(item) ? () => show("edit", item) : undefined}
					{...shown}
				/>
			) : (
				<MainValue item={item} />
			)}
			<ItemValues item={item} canWrite={canWrite(item)} {...shown} />
			<Foot item={item} />
		</>
	);
}

function Foot({ item }: { item: Item }) {
	const { m } = useI18n();
	const { tagColor, tagAddresses } = useItems();
	const navigate = useNavigate();
	return (
		<div
			className={cn(
				"-mx-inset mt-2.5 -mb-3 flex min-h-11 items-center justify-between gap-4 border-t px-inset text-ink-quiet text-tiny phone:mx-0 phone:mt-3 phone:mb-0 phone:flex-wrap phone:justify-start phone:px-4 phone:pt-3",
			)}
		>
			<span className="flex flex-wrap gap-1.5">
				{inOrder(item.tags).map((tag) => (
					<Tag
						key={tag}
						color={tagColor(tag)}
						onClick={() =>
							navigate({
								to: "/vaults/tag/$tagId",
								params: { tagId: tagAddresses.wordFor(tag) },
							})
						}
					>
						{tag}
					</Tag>
				))}
			</span>
			<span className="whitespace-nowrap">
				{m.item_changed_on({
					date: longDate(item.updatedAt),
				})}
			</span>
		</div>
	);
}
