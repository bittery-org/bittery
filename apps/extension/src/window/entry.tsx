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
	stepLabel,
	stepsOf,
	useCopy,
	useItems,
	useOneTimeCode,
	usePlatform,
	VaultSign,
	websiteOf,
} from "@bittery/app/for-extension";
import {
	Button,
	CopySign,
	cn,
	FoundText,
	HiddenSecret,
	IconButton,
	Secret,
	useCopied,
} from "@bittery/ui";
import {
	IconArrowUpRight,
	IconChevronUp,
	IconExternalLink,
	IconEye,
	IconEyeOff,
} from "@bittery/ui/icons";
import { type ReactNode, useEffect, useRef, useState } from "react";
import { useI18n } from "@/providers/i18n-provider";
import { openWebsite } from "./page";

/** An Item in a list. The open one shows its values in its own row. */
export function Entry({
	item,
	query = "",
	/** Instead of the Vault and the account: the address it was saved for. */
	detail,
	belongsHere = false,
	isOpen,
	isChosen,
	onToggle,
}: {
	item: Item;
	query?: string;
	detail?: ReactNode;
	belongsHere?: boolean;
	isOpen: boolean;
	isChosen: boolean;
	onToggle: () => void;
}) {
	const { vaultById } = useItems();
	const vault = vaultById.get(item.vaultId);
	const account = accountOf(item);
	const row = useRef<HTMLLIElement>(null);
	useEffect(() => {
		if (isOpen || isChosen) row.current?.scrollIntoView({ block: "nearest" });
	}, [isOpen, isChosen]);
	return (
		<li
			ref={row}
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
				<span className={cn("min-w-0 flex-1", !isOpen && "pr-15")}>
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
				{isOpen ? (
					<IconChevronUp className="text-ink-quiet" />
				) : (
					<span className="contents">
						<QuickCopies item={item} />
					</span>
				)}
			</div>
			{isOpen && <Open item={item} belongsHere={belongsHere} />}
		</li>
	);
}

function Open({ item, belongsHere }: { item: Item; belongsHere: boolean }) {
	const { m } = useI18n();
	const [isShown, setIsShown] = useState(false);
	const steps = stepsOf(item);
	const website = belongsHere ? null : websiteOf(item);
	const toggle = () => setIsShown(!isShown);
	return (
		<div className="px-3 pt-1 pb-2">
			{website && (
				<Button
					size="big"
					onClick={() => openWebsite(website.href)}
					className="mb-2.5 w-full"
				>
					<IconExternalLink />
					{m.window_open_website()}
				</Button>
			)}
			{steps.length > 0 && (
				<ul className="overflow-hidden rounded-in bg-well shadow-well">
					{steps.map((step) => (
						<StepRow
							key={step.name}
							item={item}
							step={step}
							isShown={isShown}
							onToggleShown={toggle}
						/>
					))}
				</ul>
			)}
			{/* Files and earlier passwords are in Bittery itself. */}
			<ItemValues
				item={{ ...item, attachments: [], passwordHistory: [] }}
				isShown={isShown}
				onToggleShown={toggle}
				canWrite={false}
			/>
			<OpenInBittery />
		</div>
	);
}

function StepRow({
	item,
	step,
	isShown,
	onToggleShown,
}: {
	item: Item;
	step: Step;
	isShown: boolean;
	onToggleShown: () => void;
}) {
	const { m } = useI18n();
	const { copyStep } = useCopy();
	const label = stepLabel(step.name);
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
					label={isShown ? m.ui_hide() : m.ui_show()}
					onClick={onToggleShown}
					className="relative text-ink-quiet"
				>
					{isShown ? <IconEyeOff /> : <IconEye />}
				</IconButton>
			)}
			<span
				{...useCopied(placeOf(item, step.name))}
				className="group/copy pointer-events-none grid size-tap place-items-center text-ink-quiet group-hover/value:text-ink"
			>
				<CopySign />
			</span>
		</li>
	);
}

function Code({ item }: { item: Item }) {
	const code = useOneTimeCode(item);
	if (code === null) return null;
	return (
		<span className="flex items-center gap-2.5 font-semibold text-lead tabular-nums">
			{code.join(" ")}
			<CodeRing period={item.totpPeriod} />
		</span>
	);
}

function OpenInBittery() {
	const { m } = useI18n();
	const { serverUrl } = usePlatform();
	return (
		<div className="mt-1 flex justify-end">
			<Button variant="quiet" onClick={() => openWebsite(serverUrl)}>
				<IconArrowUpRight />
				{m.window_open_in_bittery()}
			</Button>
		</div>
	);
}
