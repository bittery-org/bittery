import { creatableVaults } from "@bittery/client-runtime/presentation";
import type { ShareLinkSummary } from "@bittery/client-runtime/protocol";
import { useRuntimeSession } from "@bittery/client-runtime/react";
import { useI18n } from "@bittery/i18n/react";
import {
	Button,
	DialogFooter,
	FieldGroup,
	Segmented,
	Still,
	SwitchField,
} from "@bittery/ui";
import {
	IconCircleAlert,
	IconLink,
	IconOffline,
	IconUsers,
} from "@bittery/ui/icons";
import { useNavigate } from "@tanstack/react-router";
import { useRef, useState } from "react";
import { useLoss } from "../frame/leaving";
import { useItemActions } from "../items/item-actions";
import { type Item, useItems } from "../items/items-provider";
import { MoveChooser } from "../items/move-chooser";
import { isLocalServer } from "../local-server";
import { useDesktopServer, usePlatform } from "../platform";
import { useRuntimeShareHistory } from "../runtime/use-runtime-share-history";
import { useServerSendsMail } from "../runtime/use-server-meta";
import { peopleWord } from "../vaults/people";
import { AddressField, useAddresses } from "./address-field";
import {
	type CreatedShare,
	isOnlyCode,
	type ShareDraft,
	useCreatedLinks,
} from "./created-link";
import { CreatedLinksList } from "./created-links-list";
import { LinkToCopy } from "./link-to-copy";
import { useRevoke } from "./revoke-question";
import {
	DURATIONS,
	type Duration,
	momentOf,
	openedWord,
	validityOf,
	whoItIsFor,
	whoMay,
} from "./share-moment";
import { SharePreview } from "./share-preview";

/** Hands an Item to somebody without Bittery, with a link. */
export function ShareView({ item }: { item: Item }) {
	const share = useCreatedLinks().shareOf(item);
	return share ? (
		<NewLinks share={share} item={item} />
	) : (
		<LinkForm item={item} />
	);
}

const formLook =
	"grid gap-2 [--form-label:var(--spacing-label)] phone:flex phone:flex-1 phone:flex-col phone:gap-2.5";
const quietEnd = "mr-auto -ml-3 font-quiet";

function LinkForm({ item }: { item: Item }) {
	const { m } = useI18n();
	const { closeView } = useItemActions();
	const { create, draftOf, changeDraft } = useCreatedLinks();
	const { publicApi, serverUrl } = usePlatform();
	const desktop = useDesktopServer();
	const sendsMail =
		useServerSendsMail(publicApi, serverUrl) !== false && !desktop;
	const history = useRuntimeShareHistory(item.accountId, item.id, true);
	const draft = draftOf(item);
	const { who, duration, isOnce, isNamed, hasCode, isCreating, problem } =
		draft;
	const set = (part: Partial<ShareDraft>) => changeDraft(item, () => part);
	const people = useAddresses(draft, (update) => changeDraft(item, update));
	const count = who === "people" ? people.addresses.length : 1;
	const { offline } = useRuntimeSession();
	const validMs = DURATIONS[duration].ms;

	if (history.baseShareUrl === "" || (desktop && !history.baseShareUrl))
		return (
			<div className={formLook}>
				{history.failed ? (
					<div role="alert">
						<p className="mb-3 text-pretty text-ink-soft">
							{offline ? m.share_offline() : m.share_links_failed()}
						</p>
						<Button onClick={history.retry}>{m.try_again()}</Button>
					</div>
				) : (
					<p className="text-pretty text-ink-soft" role="status">
						{history.isLoading
							? m.share_links_loading()
							: isLocalServer(serverUrl)
								? m.outside_links_needed()
								: desktop
									? m.private_links_unavailable()
									: m.share_admin_disabled()}
					</p>
				)}
				<OpenLinks item={item} history={history} />
				<DialogFooter>
					<ShareWithTeam item={item} />
					<Button onClick={closeView}>{m.done()}</Button>
				</DialogFooter>
			</div>
		);

	const submit = () => {
		if (isCreating) return;
		const emails = who === "people" ? people.finish() : null;
		if (emails?.length === 0) return;
		void create(
			item,
			{
				expiresIn: duration,
				isOneTimeUse: isOnce,
				showSenderName: isNamed,
				includeOneTimeSecret: hasCode,
			},
			emails,
		);
	};

	return (
		<form
			noValidate
			data-testid="share-form"
			onSubmit={(event) => {
				event.preventDefault();
				submit();
			}}
			className={formLook}
		>
			<p className="mb-1 max-w-xl text-pretty text-ink-soft">
				{m.share_intro()}
			</p>
			<OpenLinks item={item} history={history} />
			<Still isStill={isCreating}>
				<FieldGroup
					label={m.share_who()}
					hint={sendsMail ? undefined : m.share_no_mail()}
				>
					<Segmented
						label={m.share_who()}
						value={who}
						onChange={(who) => set({ who })}
						options={[
							{ value: "anyone", label: m.share_anyone() },
							...(sendsMail
								? [
										{
											value: "people" as const,
											label: m.share_certain_people(),
										},
									]
								: []),
						]}
					/>
				</FieldGroup>
				{who === "people" && <AddressField {...people} />}
				<FieldGroup
					className="pb-0.5"
					label={m.share_valid()}
					hint={m.share_ends({
						moment: momentOf(new Date(Date.now() + validMs)),
					})}
				>
					<Segmented
						label={m.share_valid()}
						value={duration}
						onChange={(duration) => set({ duration })}
						options={(Object.keys(DURATIONS) as Duration[]).map((value) => ({
							value,
							label: DURATIONS[value].label(),
						}))}
					/>
				</FieldGroup>
				<SwitchField
					label={m.share_once()}
					note={isOnce && m.share_once_hint()}
					checked={isOnce}
					onCheckedChange={(isOnce) => set({ isOnce })}
					data-testid="share-once"
				/>
				<SwitchField
					label={m.share_name()}
					note={isNamed ? m.share_name_on() : m.share_name_off()}
					checked={isNamed}
					onCheckedChange={(isNamed) => set({ isNamed })}
					data-testid="share-name"
				/>
				{item.hasTotp && !isOnlyCode(item) && (
					<SwitchField
						label={m.share_code()}
						note={hasCode ? m.share_code_on() : m.share_code_off()}
						checked={hasCode}
						onCheckedChange={(hasCode) => set({ hasCode })}
						data-testid="share-code"
					/>
				)}
			</Still>
			{hasCode && (
				<p className="my-1 flex max-w-xl gap-2.5 text-pretty text-ink-soft [&_svg]:mt-1 [&_svg]:text-symbol">
					<IconCircleAlert />
					{m.share_code_warning()}
				</p>
			)}
			{offline && (
				<p className="flex gap-2.5 text-pretty text-ink-soft [&_svg]:mt-0.5">
					<IconOffline />
					{m.share_offline()}
				</p>
			)}
			{problem && (
				<p
					role="alert"
					data-testid="share-problem"
					className="flex gap-2.5 text-pretty text-danger-ink [&_svg]:mt-0.5"
				>
					<IconCircleAlert />
					{problem}
				</p>
			)}
			<DialogFooter className="mt-1 phone:mt-0.5">
				<ShareWithTeam item={item} />
				<Button onClick={closeView} className="phone:hidden">
					{m.cancel()}
				</Button>
				<Button
					type="submit"
					variant="main"
					disabled={offline !== null}
					busy={isCreating && m.share_creating()}
					data-testid="share-create-button"
				>
					{count > 1 ? m.share_create_many({ count }) : m.share_create()}
				</Button>
			</DialogFooter>
		</form>
	);
}

/** Whoever has Bittery gets the Item in a Vault, and sees every change. */
function ShareWithTeam({ item }: { item: Item }) {
	const { m } = useI18n();
	const { vaults } = useItems();
	const { canWrite } = useItemActions();
	const button = useRef<HTMLButtonElement>(null);
	const [isOpen, setIsOpen] = useState(false);
	const isPossible =
		canWrite(item) &&
		creatableVaults(vaults).some(
			({ id, type }) => type === "team" && id !== item.vaultId,
		);
	if (!isPossible) return null;
	return (
		<>
			<Button
				ref={button}
				variant="quiet"
				onClick={() => setIsOpen(true)}
				className={quietEnd}
			>
				<IconUsers />
				{m.share_with_team()}
			</Button>
			<MoveChooser
				item={item}
				isOpen={isOpen}
				onChange={setIsOpen}
				at={button}
			/>
		</>
	);
}

/** Whoever makes another link should know about the ones that are open. */
function OpenLinks({
	item,
	history,
}: {
	item: Item;
	history: ReturnType<typeof useRuntimeShareHistory>;
}) {
	const { m } = useI18n();
	const { show } = useItemActions();

	const { askToRevoke, question } = useRevoke(({ id }: ShareLinkSummary) =>
		history.revoke(id),
	);
	const open = history.links.filter(({ status }) => status === "active");
	const [first] = open;
	if (!first) return null;
	return (
		<div className="mb-1.5 flex items-center gap-3 rounded-in bg-well py-1.5 pr-2 pl-4 text-ink-soft text-small [&>.lucide]:text-ink-quiet">
			<IconLink />
			<p className="min-w-0 flex-1 py-1.5 [overflow-wrap:anywhere]">
				{open.length === 1
					? m.share_link_open({
							who: whoMay(first),
							validity: validityOf(first),
							opened: openedWord(first.accessCount),
						})
					: m.share_links_open({
							count: open.length,
							people: peopleWord([...new Set(open.map(whoItIsFor))], 2),
						})}
			</p>
			{open.length === 1 ? (
				<Button variant="quiet" onClick={() => askToRevoke(first, item.title)}>
					{m.share_revoke()}
				</Button>
			) : (
				<Button variant="quiet" onClick={() => show("links", item)}>
					{m.share_links_show()}
				</Button>
			)}
			{question}
		</div>
	);
}

/** The links stand here once. What nobody has copied is gone with the card. */
function NewLinks({ share, item }: { share: CreatedShare; item: Item }) {
	const { m } = useI18n();
	const { closeView } = useItemActions();
	const navigate = useNavigate();
	const { markCopied } = useCreatedLinks();
	const { terms, links } = share;
	const [first] = links;
	const isForMany = links.length > 1;
	const uncopied = links.filter(({ made, isCopied }) => made && !isCopied);
	useLoss(
		uncopied.length === 0
			? null
			: isForMany
				? {
						title: m.share_leave_many_title(),
						text: m.share_leave_many_text({
							people: peopleWord(
								uncopied.map(({ email }) => email ?? ""),
								2,
							),
						}),
						leave: m.share_leave(),
						stay: m.share_stay_many(),
					}
				: {
						title: m.share_leave_title(),
						text: m.share_leave_text(),
						leave: m.share_leave(),
						stay: m.share_stay(),
					},
	);
	const made = links.find((link) => link.made)?.made;
	if (!first || !made) return null;
	const moment = momentOf(made.endsAt);
	return (
		<div className={formLook} data-testid="share-link">
			{isForMany ? (
				<CreatedLinksList item={item} share={share} />
			) : (
				<LinkToCopy
					url={made.url}
					place={`${item.id}:link`}
					name={m.share_link()}
					label={m.share_link_only_now()}
					testId="share"
					onCopied={() => markCopied(item, [first.email])}
				/>
			)}
			<p className="max-w-xl text-pretty text-ink-soft">
				{isForMany
					? m.share_says_people()
					: first.email === null
						? m.share_says_anyone()
						: m.share_says_person({ email: first.email })}{" "}
				{terms.isOneTimeUse ? (
					<>
						<b className="font-medium text-ink">
							{isForMany ? m.share_says_once_each() : m.share_says_once()}
						</b>{" "}
						{isForMany
							? m.share_says_once_end_many({ moment })
							: m.share_says_once_end({ moment })}
					</>
				) : isForMany ? (
					m.share_says_end_many({ moment })
				) : (
					m.share_says_end({ moment })
				)}
			</p>
			<DialogFooter className="mt-1">
				<Button
					variant="quiet"
					onClick={() => navigate({ to: "/vaults/links" })}
					className={quietEnd}
				>
					{m.share_links_all()}
				</Button>
				{/^https?:\/\//i.test(made.url) && URL.canParse(made.url) && (
					<SharePreview
						item={share.item}
						origin={new URL(made.url).origin}
						terms={terms}
						isForOne={first.email !== null}
						endsAt={made.endsAt}
					/>
				)}
				<Button onClick={closeView} data-testid="share-done-button">
					{m.done()}
				</Button>
			</DialogFooter>
		</div>
	);
}
