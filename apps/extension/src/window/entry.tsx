import {
	accountOf,
	CodeRing,
	CopyClock,
	type Item,
	ItemTile,
	ItemValues,
	placeOf,
	QuickCopies,
	type Step,
	showLabel,
	stepLabel,
	stepsOf,
	useAttempt,
	useCopy,
	useItems,
	useNextStep,
	useOneTimeCode,
	VaultSign,
	websiteOf,
} from "@bittery/app/for-extension";
import type { LoginForPage } from "@bittery/client-runtime/client";
import type { RuntimeVaultOption } from "@bittery/client-runtime/presentation";
import { mapRuntimeItemsProjection } from "@bittery/client-runtime/presentation";
import type { BrowserAnswer } from "@bittery/client-runtime/protocol";
import { useRuntimeClient } from "@bittery/client-runtime/react";
import { useI18n } from "@bittery/i18n/react";
import {
	Button,
	buttonVariants,
	CopySign,
	cn,
	FoundText,
	HiddenSecret,
	IconButton,
	Menu,
	MenuContent,
	MenuItem,
	MenuTrigger,
	Secret,
	Tile,
	toast,
	useCopied,
} from "@bittery/ui";
import {
	IconArrowUpRight,
	IconEllipsis,
	IconEye,
	IconEyeOff,
	IconPencil,
	IconTriangleAlert,
} from "@bittery/ui/icons";
import { useEffect, useId, useRef, useState } from "react";
import { namesOf } from "@/lib/value-names";
import { EnterSign, RowWords, rowLine, rowLook } from "@/look/row";
import { surface } from "@/look/surface";
import { tellApp, useWindowTransport, windowRequest } from "./app";
import {
	givesTo,
	hasFieldsFor,
	openWebsite,
	type PageBelow,
	signInAtServer,
} from "./page";
import {
	AddAddress,
	ForeignPage,
	NoEncryption,
	UnclearFields,
} from "./warnings";

/** Look up just the origin in this browser profile. No path, user name or query. */
function browserIcon(href: string) {
	const icon = new URL(chrome.runtime.getURL("/_favicon/"));
	icon.searchParams.set("pageUrl", new URL(href).origin);
	icon.searchParams.set("size", "32");
	return icon.href;
}

type Fill = (item: Item, isForeign: boolean) => Promise<boolean>;
type Point = (item: Item) => Promise<void>;

/** What is at the end of a row leaves for the copy signs, which come with the pointer or the keys. */
const leaves =
	"group-focus-within/row:hidden group-hover/row:hidden [@media(hover:none)]:hidden";

/** An Item in a list. The open one shows its values in its own row. */
export function Entry({
	item,
	query = "",
	words,
	login,
	savedFor,
	page,
	onFill,
	onPoint,
	onEdit,
	isOpen,
	isChosen,
	isNext,
	isHere = false,
	onToggle,
}: {
	item: Item;
	query?: string;
	/** Instead of its title, for somebody who is on the website: who signs in there. */
	words?: { title: string; note: string };
	/** If it belongs to the page below the window. */
	login?: LoginForPage;
	/** If it is for another service of the same computer. */
	savedFor?: string;
	page: PageBelow | null;
	onFill: Fill;
	onPoint: Point;
	onEdit: (item: Item) => void;
	isOpen: boolean;
	isChosen: boolean;
	/** Enter takes it. */
	isNext: boolean;
	/** All of them are for one website, so the Vault tells them apart, and not the picture. */
	isHere?: boolean;
	onToggle: () => void;
}) {
	const { m } = useI18n();
	const { vaultById, hidesWebsiteIcons } = useItems();
	const vault = vaultById.get(item.vaultId);
	const account = accountOf(item);
	const row = useRef<HTMLLIElement>(null);
	const warningId = useId();
	useEffect(() => {
		if (isOpen || isChosen) row.current?.scrollIntoView({ block: "nearest" });
	}, [isOpen, isChosen]);
	const site = websiteOf(item);
	const website = login?.isExact ? null : site;
	return (
		// biome-ignore lint/a11y/useFocusableInteractive: the focus stays in the search field
		// biome-ignore lint/a11y/useSemanticElements: a row opens here, and no table can do that
		<li
			ref={row}
			id={item.id}
			// biome-ignore lint/a11y/noNoninteractiveElementToInteractiveRole: the same
			role="row"
			aria-selected={isChosen}
			aria-expanded={isOpen}
			aria-label={[item.title, account, vault?.name].filter(Boolean).join(", ")}
			aria-describedby={login?.losesEncryption ? warningId : undefined}
			data-row={item.id}
			data-on={(isNext && !isOpen) || undefined}
			data-open={isOpen || undefined}
			data-testid="window-entry"
			className={cn(
				isOpen
					? [
							surface,
							"group/row relative my-1 p-1.5 first:mt-0 last:mb-0 [--row-edge:0.625rem]",
						]
					: rowLook,
			)}
		>
			<div
				className={cn(
					"relative",
					rowLine,
					isOpen
						? "pr-1.5"
						: "group-focus-within/row:pr-[calc(var(--row-edge)+4.75rem)] group-hover/row:pr-[calc(var(--row-edge)+4.75rem)] [@media(hover:none)]:pr-[calc(var(--row-edge)+4.75rem)]",
				)}
			>
				<button
					type="button"
					tabIndex={-1}
					aria-expanded={isOpen}
					aria-label={item.title}
					onClick={onToggle}
					className="absolute inset-0"
				/>
				{words && isHere && vault && !isOpen ? (
					<VaultSign vault={vault} look="tile" className="size-tile" />
				) : site && !hidesWebsiteIcons ? (
					<Tile name={item.title} picture={browserIcon(site.href)} />
				) : (
					<ItemTile item={item} />
				)}
				{isOpen ? (
					<span className="min-w-0 flex-1">
						<b className="block truncate font-semibold text-lead leading-5.5 tracking-lead">
							{item.title}
						</b>
						<span className="flex min-w-0 items-center gap-2.5 text-ink-soft text-small leading-5">
							{website && (
								<button
									type="button"
									aria-label={`${m.window_open_website()}: ${website.name}`}
									onClick={() => openWebsite(website.href)}
									className="relative z-1 -my-1 flex min-h-7 min-w-0 items-center gap-1 rounded-in hover:text-ink group-has-data-asks/row:hidden"
								>
									<span className="truncate">{website.name}</span>
									<IconArrowUpRight className="size-3.5" />
								</button>
							)}
							{vault && <InVault vault={vault} />}
						</span>
					</span>
				) : words ? (
					<RowWords title={words.title} note={words.note} />
				) : (
					<RowWords
						title={<FoundText query={query}>{item.title}</FoundText>}
						note={account}
						place={
							vault && (
								<InVault vault={vault} query={query} className={leaves} />
							)
						}
					/>
				)}
				{login?.losesEncryption && (
					<IconTriangleAlert
						id={warningId}
						role="img"
						aria-label={m.window_http_title()}
						className={cn("text-symbol", isOpen && "hidden")}
					/>
				)}
				{isOpen ? (
					<More item={item} vault={vault} onEdit={onEdit} />
				) : (
					<>
						{isNext && (
							<span className={leaves}>
								<EnterSign />
							</span>
						)}
						<QuickCopies
							item={item}
							isRaised
							className="right-(--row-edge) opacity-0 focus-within:opacity-100 has-data-copied:opacity-100 group-hover/row:opacity-100 [@media(hover:none)]:opacity-100"
						/>
					</>
				)}
			</div>
			{isOpen && (
				<Open
					item={item}
					login={login}
					savedFor={savedFor}
					page={page}
					onFill={onFill}
					onPoint={onPoint}
				/>
			)}
		</li>
	);
}

/** In which Vault it lies: its sign in its colour, and its name. */
const InVault = ({
	vault,
	query = "",
	className,
}: {
	vault: RuntimeVaultOption;
	query?: string;
	className?: string;
}) => (
	<span
		className={cn(
			"flex max-w-32 shrink-0 items-center gap-1.5 text-ink-soft text-small leading-5",
			className,
		)}
	>
		<VaultSign vault={vault} className="size-3.75" />
		<span className="truncate">
			<FoundText query={query}>{vault.name}</FoundText>
		</span>
	</span>
);

/** What somebody seldom needs. */
function More({
	item,
	vault,
	onEdit,
}: {
	item: Item;
	vault: RuntimeVaultOption | undefined;
	onEdit: (item: Item) => void;
}) {
	const { m } = useI18n();
	return (
		<Menu>
			<MenuTrigger
				render={
					<IconButton label={m.item_more()} className="relative z-1">
						<IconEllipsis />
					</IconButton>
				}
			/>
			<MenuContent>
				{/* Everything else has its form in Bittery itself. */}
				{item.category === "login" && vault?.writable && !item.unsaved && (
					<MenuItem onClick={() => onEdit(item)}>
						<IconPencil />
						{m.item_edit()}
					</MenuItem>
				)}
				<MenuItem onClick={() => tellApp({ type: "open" })}>
					<IconArrowUpRight />
					{m.window_open_in_bittery()}
				</MenuItem>
			</MenuContent>
		</Menu>
	);
}

function Open({
	item,
	login,
	savedFor,
	page,
	onFill,
	onPoint,
}: {
	item: Item;
	login: LoginForPage | undefined;
	savedFor: string | undefined;
	page: PageBelow | null;
	onFill: Fill;
	onPoint: Point;
}) {
	const { m } = useI18n();
	const [asksForeign, setAsksForeign] = useState(false);
	/** The page that this Login was filled into, although it is not its own. */
	const [filled, setFilled] = useState<PageBelow | null>(null);
	const attempt = useAttempt();
	const vault = useItems().vaultById.get(item.vaultId);
	const steps = stepsOf(item);
	const transport = useWindowTransport();
	const [details, setDetails] = useState<Item>();
	useEffect(() => {
		const { accountId, projection } = item;
		const guard = projection.editGuard;
		if (!guard || !("availableSteps" in projection)) return;
		const controller = new AbortController();
		void windowRequest(
			transport,
			{ type: "detailsWindow", accountId, guard },
			controller.signal,
		)
			.then((reply: BrowserAnswer) => {
				if (reply.type !== "details" || controller.signal.aborted) return;
				const [current] = mapRuntimeItemsProjection({
					accountId,
					items: [{ ...projection, data: reply.data }],
					lastUsed: { items: {}, vaults: {} },
					vaults: [],
					nextVaultColor: "teal",
					replicaRevision: "0",
				});
				setDetails(current);
			})
			.catch(() => {});
		return () => controller.abort();
	}, [transport, item]);
	const shown =
		details?.projection.editGuard === item.projection.editGuard && details
			? details
			: item;
	const canFill = hasFieldsFor(page, item);
	const isLogin = item.category === "login";
	const gives = givesTo(page, item);
	const unclear =
		login &&
		!canFill &&
		(item.username || steps.some((it) => it.name === "password"))
			? page?.unclear
			: null;
	const isWaitedFor = login?.isExact && page?.serverWaits;
	const fill = (isForeign: boolean) =>
		attempt.run(async () => {
			if (!(await onFill(item, isForeign))) return;
			// Only somebody who may change the Login is asked whether the address belongs to it.
			if (isForeign && vault?.writable) setFilled(page);
			else window.close();
		});

	if (filled && vault)
		return <AddAddress item={item} page={filled} vault={vault} />;
	if (asksForeign && page)
		return (
			<ForeignPage
				savedFor={savedFor ?? item.url ?? ""}
				page={page}
				isBusy={attempt.isRunning}
				onBack={() => setAsksForeign(false)}
				onFill={() => void fill(true)}
			/>
		);
	/** Nothing else is to be done here, so the copies are the buttons. */
	const isRaised = !canFill && !isWaitedFor && !unclear;
	return (
		<div
			className={cn("grid gap-3 px-2.5 pb-2.5", isRaised ? "pt-1.5" : "pt-1")}
		>
			{login?.losesEncryption && <NoEncryption />}
			{canFill && (login || !isLogin) && (
				<Button
					// Without encryption nothing is suggested.
					variant={login?.losesEncryption ? "normal" : "main"}
					size="wide"
					data-fill
					disabled={attempt.isRunning}
					onClick={() => void fill(false)}
				>
					{m.window_fill()}
				</Button>
			)}
			{canFill && gives && (
				<p className="-mt-1 text-pretty text-small">
					{m.list_gives({ values: namesOf(gives, m) })}
				</p>
			)}
			{canFill && isLogin && !login && (
				<Button size="wide" onClick={() => setAsksForeign(true)}>
					{m.window_fill_here()}
				</Button>
			)}
			{isWaitedFor && (
				<Button
					// Without encryption nothing is suggested.
					variant={page.hasEncryption ? "main" : "normal"}
					size="wide"
					disabled={attempt.isRunning}
					onClick={() => void attempt.run(() => signInAtServer(page, item))}
				>
					{m.server_sign_in()}
				</Button>
			)}
			{unclear && (
				<UnclearFields
					hasChanged={unclear === "changed"}
					// Without encryption nothing is suggested.
					isSuggested={!login?.losesEncryption}
					isBusy={attempt.isRunning}
					onPoint={() =>
						void attempt.run(() =>
							onPoint(item).catch(() => {
								toast.error(m.window_fill_nothing());
							}),
						)
					}
				/>
			)}
			{steps.length > 0 && (
				<ul className="overflow-hidden rounded-in bg-well shadow-well">
					{steps.map((step, at) => (
						<StepRow
							key={step.name}
							item={item}
							step={step}
							isFirst={at === 0}
							isRaised={isRaised}
						/>
					))}
				</ul>
			)}
			{/* The same column as above. Files and earlier passwords are in Bittery itself. */}
			<div className="px-inset [--color-ink-quiet:var(--color-ink-soft)] not-first:-mt-5.5 has-[>div:empty]:hidden [&>*>*]:pr-1.75">
				<ItemValues
					item={{
						...shown,
						// The first one stands above, or is the page itself.
						urls: shown.urls.filter(
							(url) => url !== item.url || !(login?.isExact || websiteOf(item)),
						),
						attachments: [],
						passwordHistory: [],
					}}
					canWrite={false}
				/>
			</div>
		</div>
	);
}

function StepRow({
	item,
	step,
	isFirst,
	isRaised,
}: {
	item: Item;
	step: Step;
	isFirst: boolean;
	isRaised: boolean;
}) {
	const { m } = useI18n();
	const { copyStep } = useCopy();
	const label = stepLabel(step.name);
	const [isShown, setIsShown] = useState(false);
	const nextStep = useNextStep(item.id);
	const isNext = nextStep === step.name;
	const isCode = step.name === "code";
	const hides = step.isSecret && !isCode;
	const runtime = useRuntimeClient();
	const [value, setValue] = useState(step.value);
	useEffect(() => {
		setValue(step.value);
		if (isCode || (hides && !isShown) || step.value !== null) return;
		const controller = new AbortController();
		void runtime
			.readItemValue(
				{ accountId: item.accountId, itemId: item.id, step: step.name },
				{ signal: controller.signal },
			)
			.then((text) => {
				if (!controller.signal.aborted) setValue(text);
			})
			.catch(() => {});
		return () => controller.abort();
	}, [
		runtime,
		item.accountId,
		item.id,
		step.value,
		step.name,
		isCode,
		hides,
		isShown,
	]);
	return (
		<li className="group/value relative flex min-h-value items-center py-1.5 pr-1.75 pl-inset before:absolute before:inset-x-inset before:top-0 before:h-px before:bg-line first:before:hidden hover:bg-hover">
			<button
				type="button"
				aria-label={m.item_copy_step({ label })}
				onClick={() => void copyStep(item, step)}
				className="absolute inset-0"
			/>
			<span className="grid w-label shrink-0 text-ink-soft text-small">
				{label}
				<CopyClock place={placeOf(item, step.name)} />
			</span>
			<span className="pointer-events-none min-w-0 flex-1 text-value leading-5 [overflow-wrap:anywhere]">
				{isCode ? (
					<Code item={item} />
				) : !hides ? (
					value
				) : isShown ? (
					<Secret className="text-small leading-5">{value ?? ""}</Secret>
				) : (
					<HiddenSecret />
				)}
			</span>
			{hides && (
				<IconButton
					label={showLabel(label, isShown)}
					onClick={() => setIsShown(!isShown)}
					className="relative"
				>
					{isShown ? <IconEyeOff /> : <IconEye />}
				</IconButton>
			)}
			<span
				{...useCopied(placeOf(item, step.name))}
				data-next={isNext || undefined}
				className={cn(
					buttonVariants({
						variant: !isRaised
							? "quiet"
							: isNext || (isFirst && nextStep === null)
								? "main"
								: "normal",
					}),
					"group/copy pointer-events-none size-sign px-0",
					!isRaised && "group-hover/value:text-ink data-next:text-brand",
				)}
			>
				<CopySign />
			</span>
		</li>
	);
}

function Code({ item }: { item: Item }) {
	const code = useOneTimeCode(item);
	if (!code) return null;
	return (
		<span className="flex items-center gap-2.5 font-semibold text-big tabular-nums tracking-[-0.01em]">
			{code.join(" ")}
			<CodeRing period={item.totpPeriod} />
		</span>
	);
}
