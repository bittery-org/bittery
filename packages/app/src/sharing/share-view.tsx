import { creatableVaults } from "@bittery/client-runtime/presentation";
import type { ShareLinkSummary } from "@bittery/client-runtime/protocol";
import { useI18n } from "@bittery/i18n/react";
import {
	Button,
	CopyButton,
	copyText,
	DialogFooter,
	Field,
	FieldGroup,
	Input,
	Segmented,
	SwitchField,
	toast,
} from "@bittery/ui";
import { IconCircleAlert, IconLink, IconUsers } from "@bittery/ui/icons";
import { useNavigate } from "@tanstack/react-router";
import { useRef, useState } from "react";
import { useLoss } from "../frame/leaving";
import { useItemActions } from "../items/item-actions";
import { type Item, useItems } from "../items/items-provider";
import { MoveChooser } from "../items/move-chooser";
import { isEmail } from "../outside/email";
import { usePlatform } from "../platform";
import { useRuntimeShareHistory } from "../runtime/use-runtime-share-history";
import { useServerSendsMail } from "../runtime/use-server-sends-mail";
import { type CreatedLink, useCreatedLinks } from "./created-link";
import { useRevoke } from "./revoke-question";
import {
	DURATIONS,
	type Duration,
	momentOf,
	openedWord,
	validityOf,
	whoMay,
} from "./share-moment";
import { SharePreview } from "./share-preview";

/** Hands an Item to somebody without Bittery, with a link. */
export function ShareView({ item }: { item: Item }) {
	const link = useCreatedLinks().linkOf(item);
	return link ? <NewLink link={link} item={item} /> : <LinkForm item={item} />;
}

const formLook =
	"grid gap-2 [--form-label:var(--spacing-label)] phone:flex phone:flex-1 phone:flex-col phone:gap-2.5";
const quietEnd = "mr-auto -ml-3 font-quiet";

function LinkForm({ item }: { item: Item }) {
	const { m } = useI18n();
	const { closeView } = useItemActions();
	const { create } = useCreatedLinks();
	const sendsMail = useServerSendsMail(usePlatform().publicApi) !== false;
	const [who, setWho] = useState<"anyone" | "email-restricted">("anyone");
	const [email, setEmail] = useState("");
	const [emailProblem, setEmailProblem] = useState<string>();
	const [duration, setDuration] = useState<Duration>("7days");
	const [isOnce, setIsOnce] = useState(false);
	const [isNamed, setIsNamed] = useState(true);
	// An Item that is nothing but a code has nothing else to share.
	const isOnlyCode = item.category === "totp";
	const [hasCode, setHasCode] = useState(isOnlyCode);
	const [isCreating, setIsCreating] = useState(false);
	const [problem, setProblem] = useState<string | null>(null);
	const emailInput = useRef<HTMLInputElement>(null);
	const validMs = DURATIONS[duration].ms;

	const submit = async () => {
		if (isCreating) return;
		const address = email.trim().toLowerCase();
		if (who === "email-restricted" && !isEmail(address)) {
			setEmailProblem(m.form_problem_email());
			emailInput.current?.focus();
			return;
		}
		setIsCreating(true);
		setProblem(null);
		setProblem(
			await create(item, {
				accessMode: who,
				expiresIn: duration,
				isOneTimeUse: isOnce,
				allowedEmails: who === "email-restricted" ? [address] : undefined,
				showSenderName: isNamed,
				includeOneTimeSecret: hasCode,
			}),
		);
		setIsCreating(false);
	};

	return (
		<form
			noValidate
			data-testid="share-form"
			onSubmit={(event) => {
				event.preventDefault();
				void submit();
			}}
			className={formLook}
		>
			<p className="mb-1 max-w-xl text-pretty text-ink-soft">
				{m.share_intro()}
			</p>
			<OpenLinks item={item} />
			<FieldGroup
				label={m.share_who()}
				hint={sendsMail ? undefined : m.share_no_mail()}
			>
				<Segmented
					label={m.share_who()}
					value={who}
					onChange={setWho}
					options={[
						{ value: "anyone", label: m.share_anyone() },
						...(sendsMail
							? [
									{
										value: "email-restricted" as const,
										label: m.share_one_person(),
									},
								]
							: []),
					]}
				/>
			</FieldGroup>
			{who === "email-restricted" && (
				<Field
					className="pb-0.5"
					label={m.item_value_email()}
					hint={m.share_one_person_hint()}
					error={emailProblem}
				>
					<Input
						ref={emailInput}
						autoFocus
						type="email"
						autoCapitalize="off"
						data-testid="share-email"
						value={email}
						onValueChange={(next) => {
							setEmail(next);
							setEmailProblem(undefined);
						}}
					/>
				</Field>
			)}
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
					onChange={setDuration}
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
				onCheckedChange={setIsOnce}
				data-testid="share-once"
			/>
			<SwitchField
				label={m.share_name()}
				note={isNamed ? m.share_name_on() : m.share_name_off()}
				checked={isNamed}
				onCheckedChange={setIsNamed}
				data-testid="share-name"
			/>
			{item.totpSecret && !isOnlyCode && (
				<SwitchField
					label={m.share_code()}
					note={hasCode ? m.share_code_on() : m.share_code_off()}
					checked={hasCode}
					onCheckedChange={setHasCode}
					data-testid="share-code"
				/>
			)}
			{hasCode && (
				<p className="my-1 flex max-w-xl gap-2.5 text-pretty text-ink-soft [&_svg]:mt-1 [&_svg]:text-symbol">
					<IconCircleAlert />
					{m.share_code_warning()}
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
					busy={isCreating && m.share_creating()}
					data-testid="share-create-button"
				>
					{m.share_create()}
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
function OpenLinks({ item }: { item: Item }) {
	const { m } = useI18n();
	const { show } = useItemActions();
	const history = useRuntimeShareHistory(item.accountId, item.id, true);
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
					: m.share_links_open({ count: open.length })}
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

/** The link stands here once. Without a copy it is gone with the card. */
function NewLink({ link, item }: { link: CreatedLink; item: Item }) {
	const { m } = useI18n();
	const { closeView } = useItemActions();
	const navigate = useNavigate();
	const { markCopied } = useCreatedLinks();
	const { terms, url, isCopied } = link;
	const place = `${item.id}:link`;
	useLoss(
		isCopied
			? null
			: {
					title: m.share_leave_title(),
					text: m.share_leave_text(),
					leave: m.share_leave(),
					stay: m.share_stay(),
				},
	);
	const copy = async () => {
		try {
			await copyText(url, {
				place,
				isSecret: true,
				announcement: m.item_copied_secret({ label: m.share_link() }),
			});
			markCopied();
		} catch {
			toast.error(m.copy_failed());
		}
	};
	const moment = momentOf(link.endsAt);
	return (
		<div className={formLook} data-testid="share-link">
			<div className="relative -mx-inset mb-1 grid min-h-18 grid-cols-[minmax(0,1fr)_auto] items-center gap-x-4 rounded-in bg-well py-3.5 pr-4 pl-inset shadow-well phone:mx-0 phone:grid-cols-1 phone:p-4">
				<div>
					<p className="text-ink-quiet text-tiny leading-4.5 phone:leading-5">
						{m.share_link_only_now()}
					</p>
					<p
						data-testid="share-link-value"
						className="select-all pr-5 font-mono text-small leading-5 [overflow-wrap:anywhere] phone:pr-0"
					>
						{url}
					</p>
				</div>
				<CopyButton
					place={place}
					variant="main"
					size="big"
					data-first-focus=""
					data-testid="share-copy-button"
					onClick={() => void copy()}
					className="phone:mt-3.5 phone:h-12 phone:text-row"
				>
					{m.share_copy()}
				</CopyButton>
			</div>
			<p className="max-w-xl text-pretty text-ink-soft">
				{terms.accessMode === "anyone"
					? m.share_says_anyone()
					: m.share_says_person({
							email: terms.allowedEmails?.join(", ") ?? "",
						})}{" "}
				{terms.isOneTimeUse ? (
					<>
						<b className="font-medium text-ink">{m.share_says_once()}</b>{" "}
						{m.share_says_once_end({ moment })}
					</>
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
				<SharePreview item={item} link={link} />
				<Button onClick={closeView} data-testid="share-done-button">
					{m.done()}
				</Button>
			</DialogFooter>
		</div>
	);
}
