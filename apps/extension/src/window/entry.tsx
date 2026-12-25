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
	usePlatform,
	VaultSign,
	websiteOf,
} from "@bittery/app/for-extension";
import type { LoginForPage } from "@bittery/client-runtime/client";
import {
	Button,
	CopySign,
	cn,
	FoundText,
	HiddenSecret,
	IconButton,
	Secret,
	toast,
	useCopied,
} from "@bittery/ui";
import {
	IconArrowUpRight,
	IconChevronUp,
	IconExternalLink,
	IconEye,
	IconEyeOff,
	IconPencil,
	IconTriangleAlert,
} from "@bittery/ui/icons";
import { type ReactNode, useEffect, useId, useRef, useState } from "react";
import { namesOf } from "@/lib/value-names";
import { useI18n } from "@/providers/i18n-provider";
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

type Fill = (item: Item, isForeign: boolean) => Promise<boolean>;
type Point = (item: Item) => Promise<void>;

/** An Item in a list. The open one shows its values in its own row. */
export function Entry({
	item,
	query = "",
	/** Instead of the Vault and the account: the address it was saved for. */
	detail,
	login,
	savedFor,
	page,
	onFill,
	onPoint,
	onEdit,
	isOpen,
	isChosen,
	onToggle,
}: {
	item: Item;
	query?: string;
	detail?: ReactNode;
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
	onToggle: () => void;
}) {
	const { m } = useI18n();
	const { vaultById } = useItems();
	const vault = vaultById.get(item.vaultId);
	const account = accountOf(item);
	const row = useRef<HTMLLIElement>(null);
	const warningId = useId();
	useEffect(() => {
		if (isOpen || isChosen) row.current?.scrollIntoView({ block: "nearest" });
	}, [isOpen, isChosen]);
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
			data-testid="window-entry"
			className={cn(
				"group/row relative not-first:before:absolute not-first:before:top-0 not-first:before:right-3 not-first:before:left-14 not-first:before:h-px not-first:before:bg-line",
				isChosen && !isOpen && "bg-hover",
			)}
		>
			<div className="relative flex min-h-13 items-center gap-3 px-3 py-1.5 hover:bg-hover">
				<button
					type="button"
					tabIndex={-1}
					aria-expanded={isOpen}
					aria-label={item.title}
					onClick={onToggle}
					className="absolute inset-0"
				/>
				<ItemTile item={item} />
				<span
					className={cn(
						"min-w-0 flex-1",
						!isOpen && (login?.losesEncryption ? "pr-21" : "pr-15"),
					)}
				>
					<span className="block truncate font-medium text-row leading-5">
						<FoundText query={query}>{item.title}</FoundText>
					</span>
					<span className="flex min-w-0 items-center gap-1.5 text-ink-soft text-small leading-4.5">
						{detail ?? (
							<>
								{vault && (
									<>
										<VaultSign vault={vault} className="size-3.5" />
										<span className="max-w-32 shrink-0 truncate">
											<FoundText query={query}>{vault.name}</FoundText>
										</span>
									</>
								)}
								{account && (
									<span className="truncate before:content-['·_']">
										{account}
									</span>
								)}
							</>
						)}
					</span>
				</span>
				{login?.losesEncryption && (
					<IconTriangleAlert
						id={warningId}
						role="img"
						aria-label={m.window_http_title()}
						className={cn(
							"absolute right-19 size-4 text-symbol",
							isOpen && "hidden",
						)}
					/>
				)}
				{isOpen ? (
					<IconChevronUp className="text-ink-quiet" />
				) : (
					<span className="contents">
						<QuickCopies item={item} />
					</span>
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
					onEdit={onEdit}
				/>
			)}
		</li>
	);
}

function Open({
	item,
	login,
	savedFor,
	page,
	onFill,
	onPoint,
	onEdit,
}: {
	item: Item;
	login: LoginForPage | undefined;
	savedFor: string | undefined;
	page: PageBelow | null;
	onFill: Fill;
	onPoint: Point;
	onEdit: (item: Item) => void;
}) {
	const { m } = useI18n();
	const [asksForeign, setAsksForeign] = useState(false);
	/** The page that this Login was filled into, although it is not its own. */
	const [filled, setFilled] = useState<PageBelow | null>(null);
	const attempt = useAttempt();
	const { serverUrl } = usePlatform();
	const vault = useItems().vaultById.get(item.vaultId);
	const steps = stepsOf(item);
	const website = login ? null : websiteOf(item);
	const canFill = hasFieldsFor(page, item);
	const isLogin = item.category === "login";
	const gives = givesTo(page, item);
	const unclear =
		login && !canFill && (item.username || item.password)
			? page?.unclear
			: null;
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
	return (
		<div className="px-3 pt-1 pb-2">
			{login?.losesEncryption && <NoEncryption />}
			{canFill && (login || !isLogin) && (
				<Button
					// Without encryption nothing is suggested.
					variant={login?.losesEncryption ? "normal" : "main"}
					size="big"
					data-fill
					disabled={attempt.isRunning}
					onClick={() => void fill(false)}
					className="mb-2.5 w-full"
				>
					{m.window_fill()}
				</Button>
			)}
			{canFill && gives && (
				<p className="-mt-1 mb-2.5 px-1 text-pretty text-small">
					{m.list_gives({ values: namesOf(gives, m) })}
				</p>
			)}
			{login?.isExact && page?.serverWaits && (
				<Button
					// Without encryption nothing is suggested.
					variant={page.hasEncryption ? "main" : "normal"}
					size="big"
					disabled={attempt.isRunning}
					onClick={() => void attempt.run(() => signInAtServer(page, item))}
					className="mb-2.5 w-full"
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
			{website && (
				<div className="mb-2.5 flex gap-1.5">
					<Button
						size="big"
						onClick={() => openWebsite(website.href)}
						className="flex-1"
					>
						<IconExternalLink />
						{m.window_open_website()}
					</Button>
					{canFill && (
						<Button
							variant="quiet"
							size="big"
							onClick={() => setAsksForeign(true)}
						>
							{m.window_fill_here()}
						</Button>
					)}
				</div>
			)}
			{steps.length > 0 && (
				<ul className="overflow-hidden rounded-in bg-well shadow-well">
					{steps.map((step) => (
						<StepRow key={step.name} item={item} step={step} />
					))}
				</ul>
			)}
			{/* Files and earlier passwords are in Bittery itself. */}
			<ItemValues
				item={{ ...item, attachments: [], passwordHistory: [] }}
				canWrite={false}
			/>
			<div className="mt-1 flex justify-end">
				{/* Everything else has its form in Bittery itself. */}
				{item.category === "login" && vault?.writable && !item.unsaved && (
					<Button
						variant="quiet"
						onClick={() => onEdit(item)}
						className="mr-auto"
					>
						<IconPencil />
						{m.item_edit()}
					</Button>
				)}
				<Button variant="quiet" onClick={() => openWebsite(serverUrl)}>
					<IconArrowUpRight />
					{m.window_open_in_bittery()}
				</Button>
			</div>
		</div>
	);
}

function StepRow({ item, step }: { item: Item; step: Step }) {
	const { m } = useI18n();
	const { copyStep } = useCopy();
	const label = stepLabel(step.name);
	const [isShown, setIsShown] = useState(false);
	const isNext = useNextStep(item.id) === step.name;
	const isCode = step.name === "code";
	const hides = step.isSecret && !isCode;
	return (
		<li className="group/value relative flex min-h-10.5 items-center gap-1 pr-1.5 pl-3 not-first:border-t hover:bg-hover">
			<button
				type="button"
				aria-label={m.item_copy_step({ label })}
				onClick={() => void copyStep(item, step)}
				className="absolute inset-0"
			/>
			<span className="grid w-24 shrink-0 text-ink-soft text-small">
				{label}
				<CopyClock place={placeOf(item, step.name)} />
			</span>
			<span className="pointer-events-none min-w-0 flex-1 py-2 text-row leading-5 [overflow-wrap:anywhere]">
				{isCode ? (
					<Code item={item} />
				) : !hides ? (
					step.value
				) : isShown ? (
					<Secret className="text-small leading-5">{step.value ?? ""}</Secret>
				) : (
					<HiddenSecret />
				)}
			</span>
			{hides && (
				<IconButton
					label={showLabel(label, isShown)}
					onClick={() => setIsShown(!isShown)}
					className="relative text-ink-quiet"
				>
					{isShown ? <IconEyeOff /> : <IconEye />}
				</IconButton>
			)}
			<span
				{...useCopied(placeOf(item, step.name))}
				data-next={isNext || undefined}
				className="group/copy pointer-events-none grid size-tap place-items-center text-ink-quiet group-hover/value:text-ink data-next:text-brand"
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
		<span className="flex items-center gap-2.5 font-semibold text-lead tabular-nums">
			{code.join(" ")}
			<CodeRing period={item.totpPeriod} />
		</span>
	);
}
