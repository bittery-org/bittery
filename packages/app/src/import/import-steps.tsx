import { formatNumber } from "@bittery/i18n/format/browser";
import { getLocale } from "@bittery/i18n/paraglide/runtime";
import { useI18n } from "@bittery/i18n/react";
import {
	Button,
	type Choice,
	Chooser,
	ChosenField,
	cn,
	Lines,
	LogoSign,
	plain,
	QuietPlace,
	Tile,
} from "@bittery/ui";
import {
	IconArrowRight,
	IconChevronRight,
	IconCircleAlert,
	IconCircleCheck,
	IconFileText,
	IconFileUp,
	IconPlus,
} from "@bittery/ui/icons";
import { useNavigate } from "@tanstack/react-router";
import { type DragEvent, type ReactNode, useId, useRef, useState } from "react";
import { useItems } from "../items/items-provider";
import { MasterPasswordField } from "../settings/master-password-field";
import {
	SettingEnd,
	SettingForm,
	SettingText,
	settingStack,
} from "../settings/setting-row";
import { useVaultChoices } from "../vaults/vault-look";
import {
	getImportProvider,
	type ImportProviderId,
	type ImportWarning,
	importProviders,
} from "./formats";
import { type BegunImport, thereOf } from "./import-memory";
import type { ImportProgress, ImportReport } from "./import-run";
import { warningText } from "./import-texts";
import { providerMark } from "./provider-marks";
import type { FoundExport, FoundVault } from "./read-export";
import type { Rest, Targets } from "./use-import";

/** ".json or .csv" */
const endingsOf = (id: ImportProviderId) =>
	new Intl.ListFormat(getLocale(), { type: "disjunction" }).format(
		getImportProvider(id).fileAccept.split(","),
	);

export function ChooseProvider({
	begun,
	isOverElsewhere = false,
	onChoose,
	onForget,
}: {
	/** Another tab was faster, so there is nothing left to do for this file. */
	isOverElsewhere?: boolean;
	/** What stopped in the middle, until the same file comes again. */
	begun: readonly BegunImport[];
	onChoose: (id: ImportProviderId) => void;
	onForget: () => void;
}) {
	const { m } = useI18n();
	return (
		<div className={settingStack}>
			{isOverElsewhere && (
				<SettingText role="status">
					<b>{m.import_elsewhere_over()}</b>
				</SettingText>
			)}
			{begun.map(({ hash, parts, total }) => (
				<SettingText key={hash} data-testid="import-begun">
					<b>
						{m.import_open({
							done: formatNumber(
								parts.reduce((sum, part) => sum + thereOf(part), 0),
							),
							total: formatNumber(total),
						})}
					</b>{" "}
					{m.import_open_text()}
				</SettingText>
			))}
			{begun.length > 0 && (
				<Button
					variant="quietLink"
					className="mb-2 justify-self-start"
					onClick={onForget}
				>
					{m.import_open_forget()}
				</Button>
			)}
			<SettingText>{m.import_from()}</SettingText>
			<ul>
				{importProviders.map(({ id, title }, index) => (
					<li key={id}>
						<button
							type="button"
							data-first-focus={index === 0 || undefined}
							data-testid={`import-provider-${id}`}
							onClick={() => onChoose(id)}
							className="-mx-inset flex min-h-13 w-[calc(100%+2*var(--spacing-inset))] items-center gap-3 rounded-in px-inset py-1.5 text-left transition-colors hover:bg-hover"
						>
							<Tile
								name={title}
								picture={providerMark(id)}
								sign={
									id === "bittery-bttrx" && (
										<LogoSign className="h-[54%] w-auto text-brand" />
									)
								}
							/>
							<span className="min-w-0 flex-1">
								<span className="block leading-5">{title}</span>
								<span className="block text-ink-quiet text-small leading-4.5">
									{id === "1password-1pux"
										? m.import_1pux()
										: id === "kdbx"
											? m.import_kdbx()
											: m.import_export_as({ format: endingsOf(id) })}
								</span>
							</span>
							<IconChevronRight className="text-ink-quiet" />
						</button>
					</li>
				))}
			</ul>
		</div>
	);
}

export function ChooseFile({
	providerId,
	isReading = false,
	lockedFile,
	onUnlock,
	error,
	onFile,
	onBack,
}: {
	providerId: ImportProviderId;
	isReading?: boolean;
	error?: string;
	onFile: (file: File, others: File[]) => void;
	lockedFile?: File;
	onUnlock: (file: File, password: string, keyFile?: File) => void;
	onBack: () => void;
}) {
	const { m } = useI18n();
	const input = useRef<HTMLInputElement>(null);
	const [isOver, setIsOver] = useState(false);
	const {
		title,
		fileAccept,
		multiple,
		unlockHelp,
		keyFile: acceptsKeyFile,
		help,
		hint,
	} = getImportProvider(providerId);
	const [password, setPassword] = useState("");
	const [keyFile, setKeyFile] = useState<File>();
	const folder = useRef<HTMLInputElement>(null);
	function select(files: FileList | null) {
		const [first, ...others] = Array.from(files ?? []);
		if (first && !isReading) onFile(first, multiple ? others : []);
	}
	const onDrag = (event: DragEvent) => {
		event.preventDefault();
		setIsOver(event.type === "dragover");
		if (event.type === "drop") select(event.dataTransfer.files);
	};
	if (lockedFile)
		return (
			<SettingForm
				onSubmit={() => {
					if (isReading || (!password && !keyFile)) return;
					onUnlock(lockedFile, password, keyFile);
					setPassword("");
				}}
			>
				<SettingText>{unlockHelp && m[unlockHelp]()}</SettingText>
				<MasterPasswordField
					id="import-password"
					isFirst
					label={m.import_file_password()}
					value={password}
					onChange={setPassword}
				/>
				{acceptsKeyFile && (
					<div className="flex items-center gap-2">
						<Button disabled={isReading} onClick={() => input.current?.click()}>
							{m.import_key_file()}
						</Button>
						<input
							ref={input}
							hidden
							type="file"
							data-testid="import-key-input"
							onChange={({ currentTarget }) => {
								setKeyFile(currentTarget.files?.[0]);
								currentTarget.value = "";
							}}
						/>
						{keyFile && (
							<>
								<span className="truncate">{keyFile.name}</span>
								<Button variant="quiet" onClick={() => setKeyFile(undefined)}>
									{m.import_remove_key()}
								</Button>
							</>
						)}
					</div>
				)}
				{error && (
					<p
						role="alert"
						data-testid="import-error"
						className="text-danger-ink text-small"
					>
						{error}
					</p>
				)}
				<SettingEnd>
					<Button
						variant="quiet"
						disabled={isReading}
						onClick={() => {
							setKeyFile(undefined);
							setPassword("");
							onBack();
						}}
					>
						{m.import_other_file()}
					</Button>
					<Button
						type="submit"
						variant="main"
						data-testid="import-unlock"
						disabled={!password && !keyFile}
						busy={isReading && m.import_reading()}
					>
						{m.import_open_file()}
					</Button>
				</SettingEnd>
			</SettingForm>
		);
	return (
		<div className={settingStack}>
			{/* biome-ignore lint/a11y/noStaticElementInteractions: whoever cannot drag has the button */}
			<div
				onDragOver={onDrag}
				onDragLeave={onDrag}
				onDrop={onDrag}
				className={cn(
					"grid justify-items-center gap-3 rounded-in border border-line-strong border-dashed px-4 pt-7 pb-5 text-center",
					isOver && "border-transparent shadow-ring",
				)}
			>
				<p>{help ? m[help]() : m.import_drop({ app: title })}</p>
				{hint && <SettingText>{m[hint]()}</SettingText>}
				<Button
					variant="main"
					data-first-focus
					busy={isReading && m.import_reading()}
					onClick={() => input.current?.click()}
				>
					<IconFileUp />
					{m.import_choose_file()}
				</Button>
				{multiple && (
					<>
						<Button
							variant="quiet"
							disabled={isReading}
							onClick={() => folder.current?.click()}
						>
							{m.import_choose_folder()}
						</Button>
						<input
							type="file"
							hidden
							ref={folder}
							{...{ webkitdirectory: "" }}
							onChange={({ currentTarget }) => {
								select(currentTarget.files);
								currentTarget.value = "";
							}}
						/>
					</>
				)}
				<small className="text-pretty text-ink-quiet text-small">
					{m.import_stays_here()}
				</small>
				<input
					ref={input}
					type="file"
					accept={fileAccept}
					multiple={multiple}
					hidden
					data-testid="import-file-input"
					onChange={({ currentTarget }) => {
						select(currentTarget.files);
						currentTarget.value = "";
					}}
				/>
			</div>
			{error && (
				<p
					role="alert"
					data-testid="import-error"
					className="flex gap-1.5 text-danger-ink text-small [&_svg]:mt-0.5 [&_svg]:size-3.5 [&_svg]:shrink-0"
				>
					<IconCircleAlert />
					{error}
				</p>
			)}
			<SettingEnd>
				<Button
					variant="quiet"
					onClick={onBack}
					disabled={isReading}
					className="-ml-3 mr-auto"
				>
					{m.import_other_app()}
				</Button>
			</SettingEnd>
		</div>
	);
}

/** A list of Vaults that scrolls in itself, so that the buttons below it stay in sight. */
export const longLines =
	"max-h-76 overflow-y-auto overscroll-contain [scrollbar-color:var(--color-line-strong)_transparent] [scrollbar-width:thin] phone:max-h-none";

/** So many Vaults of the file stand there by themselves. More of them are one answer. */
const FEW = 8;

export function Found({
	providerId,
	found: { vaults, itemCount, warnings },
	targets,
	suggestionCount,
	onTarget,
	onNext,
	onStart,
	onBack,
}: {
	providerId: ImportProviderId;
	found: FoundExport;
	targets: Targets;
	/** For so many Vaults there is still a question. */
	suggestionCount: number;
	onTarget: (sourceId: string, vaultId: string | null) => void;
	onNext: () => void;
	onStart: () => void;
	onBack: () => void;
}) {
	const { m } = useI18n();
	const { sortedVaults, names } = useItems();
	// A matching title is a hint for the preview. It never removes an Item from the import.
	let sameTitle = 0;
	for (const vault of vaults) {
		const target = targets[vault.id];
		if (!target) continue;
		for (const { draft } of vault.items)
			if (names.hasTitleInVault(target, draft.data.title)) sameTitle++;
	}
	const fileCount = vaults.reduce(
		(sum, vault) =>
			sum +
			Array.from(vault.files?.values() ?? []).reduce(
				(n, files) => n + files.length,
				0,
			),
		0,
	);
	const [isAll, setIsAll] = useState(vaults.length <= FEW);
	// Where other people see the Items, or could be meant to, is in sight until the import begins.
	const shared = sortedVaults.filter(
		({ type, writable }) => type === "team" && writable,
	);
	const shown = isAll
		? vaults
		: vaults.filter((vault) =>
				shared.some(
					({ id, name }) =>
						id === targets[vault.id] || plain(name) === plain(vault.name),
				),
			);
	if (itemCount === 0)
		return (
			<div className="pb-4 [&>section]:pt-2">
				<QuietPlace
					sign={<IconFileText />}
					title={m.import_nothing()}
					actions={
						<Button variant="main" data-first-focus onClick={onBack}>
							<IconFileUp />
							{m.import_other_file()}
						</Button>
					}
				>
					{m.import_nothing_text({
						app: getImportProvider(providerId).title,
						format: endingsOf(providerId),
					})}
				</QuietPlace>
				<Warnings warnings={warnings} />
			</div>
		);
	return (
		<div className={settingStack} data-testid="import-found">
			<p className="flex items-baseline gap-1.5 text-ink-quiet [&_b]:font-semibold [&_b]:text-hero [&_b]:text-ink [&_b]:tabular-nums [&_b]:leading-9 [&_b]:tracking-hero">
				<b>{formatNumber(itemCount)}</b>
				<span>{itemCount === 1 ? m.item() : m.items()}</span>
				<b className="ml-5">{formatNumber(vaults.length)}</b>
				<span>{vaults.length === 1 ? m.vault() : m.vaults()}</span>
			</p>
			<SettingText>
				{vaults.length > FEW ? m.import_each_vault() : m.import_where_to()}
			</SettingText>
			{shown.length > 0 && (
				<Lines className={longLines}>
					{shown.map((vault) => (
						<Target
							key={vault.id}
							vault={vault}
							count={vault.items.length}
							vaultId={targets[vault.id] ?? null}
							onChange={(vaultId) => onTarget(vault.id, vaultId)}
						/>
					))}
				</Lines>
			)}
			{!isAll && (
				<Button
					variant="quietLink"
					className="justify-self-start"
					onClick={() => setIsAll(true)}
				>
					{m.import_see_all({ count: vaults.length })}
				</Button>
			)}
			{sameTitle > 0 && (
				<SettingText>
					{sameTitle === 1
						? m.import_same_title_one()
						: m.import_same_title({ count: formatNumber(sameTitle) })}
				</SettingText>
			)}
			{fileCount > 0 && (
				<SettingText>{m.import_files_found({ count: fileCount })}</SettingText>
			)}
			<Warnings warnings={warnings} />
			<SettingEnd>
				<Button onClick={onBack} className="phone:hidden">
					{m.ui_back()}
				</Button>
				<Button
					variant="main"
					data-first-focus
					data-testid="import-confirm-button"
					onClick={suggestionCount > 0 ? onNext : onStart}
				>
					{suggestionCount > 0
						? m.outside_continue()
						: itemCount === 1
							? m.import_start_one()
							: m.import_start({ count: formatNumber(itemCount) })}
				</Button>
			</SettingEnd>
		</div>
	);
}

const NEW = "new";

function Target({
	vault,
	count,
	vaultId,
	onChange,
}: {
	vault: FoundVault;
	/** So many Items go there. */
	count: number;
	vaultId: string | null;
	onChange: (vaultId: string | null) => void;
}) {
	const { m } = useI18n();
	const { sortedVaults } = useItems();
	const options: Choice[] = [
		{ value: NEW, label: m.vault_new(), sign: <IconPlus /> },
		...useVaultChoices(sortedVaults.filter(({ writable }) => writable)),
	];
	const value = vaultId ?? NEW;
	return (
		<li
			data-testid="import-vault"
			className="grid min-h-13 grid-cols-[minmax(0,1fr)_auto_15rem] items-center gap-3 border-t first:border-t-0 phone:grid-cols-1 phone:gap-1.5 phone:py-3"
		>
			<div className="min-w-0">
				<p className="truncate leading-5">{vault.name}</p>
				<p className="text-ink-quiet text-small leading-4.5">
					{count === 1
						? m.items_count_one()
						: m.items_count({ count: formatNumber(count) })}
				</p>
			</div>
			<IconArrowRight className="text-ink-quiet phone:hidden" />
			<Chooser
				title={m.import_target_question({ vault: vault.name })}
				ask={m.vault_find()}
				options={options}
				first={[NEW]}
				value={value}
				onChoose={(next) => onChange(next === NEW ? null : next)}
				trigger={
					<ChosenField
						label={m.import_target({ vault: vault.name })}
						choice={options.find((option) => option.value === value)}
					/>
				}
			/>
		</li>
	);
}

/** What does not come along. The first look says how much, the second one what. */
function Warnings({ warnings }: { warnings: readonly ImportWarning[] }) {
	const { m } = useI18n();
	const [isOpen, setIsOpen] = useState(false);
	const id = useId();
	if (warnings.length === 0) return null;
	return (
		<div className="text-ink-soft text-small">
			<p className="flex flex-wrap items-center gap-x-1.5">
				<IconCircleAlert className="size-3.5 text-symbol" />
				{warnings.length === 1
					? m.import_warnings_one()
					: m.import_warnings({ count: formatNumber(warnings.length) })}
				<Button
					variant="quietLink"
					aria-expanded={isOpen}
					aria-controls={id}
					onClick={() => setIsOpen(!isOpen)}
				>
					{isOpen ? m.ui_hide() : m.ui_show()}
				</Button>
			</p>
			{isOpen && (
				<ul
					id={id}
					data-testid="import-warnings"
					className="mt-1.5 grid max-h-40 gap-1 overflow-y-auto text-pretty text-ink-quiet"
				>
					{warnings.map((warning, index) => (
						// biome-ignore lint/suspicious/noArrayIndexKey: the list never changes
						<li key={index}>{warningText(warning, m)}</li>
					))}
				</ul>
			)}
		</div>
	);
}

export function Running({
	progress: { name, done, total, isHandedOver },
	isHeld,
	isFromBefore = false,
	rests = [],
	targets,
	onTarget,
	onHold,
	onGoOn,
	onStartOver,
}: {
	progress: ImportProgress;
	isHeld: boolean;
	isFromBefore?: boolean;
	rests?: readonly Rest[];
	targets: Targets;
	onTarget: (sourceId: string, vaultId: string | null) => void;
	onHold: () => void;
	onGoOn: () => void;
	onStartOver: () => void;
}) {
	const { m } = useI18n();
	const [isHolding, setIsHolding] = useState(false);
	const counts = {
		done: formatNumber(done),
		total: formatNumber(total),
	};
	return (
		<div className={settingStack} data-testid="import-running">
			<div role="status" className="grid gap-3 pt-3 pb-2">
				<p className="flex justify-between gap-4">
					<b className="truncate font-medium">
						{isHeld ? m.import_held_at(counts) : name}
					</b>
					{!isHeld && (
						<span className="shrink-0 text-ink-quiet tabular-nums">
							{m.import_count(counts)}
						</span>
					)}
				</p>
				<div className="h-1.5 overflow-hidden rounded-full bg-line-strong">
					<div
						className="h-full rounded-full bg-brand transition-[width] duration-slow"
						style={{ width: `${total === 0 ? 0 : (done / total) * 100}%` }}
					/>
				</div>
				<small className="text-pretty text-ink-quiet text-small">
					{isFromBefore
						? m.import_before_text()
						: isHeld
							? m.import_held_text()
							: isHandedOver
								? m.import_handed_over_text()
								: m.import_running_text()}
				</small>
			</div>
			{isHeld && rests.length > 0 && (
				<>
					<SettingText role="status">{m.import_target_changed()}</SettingText>
					<Lines className={longLines}>
						{rests.map(({ vault, count }) => (
							<Target
								key={vault.id}
								vault={vault}
								count={count}
								vaultId={targets[vault.id] ?? null}
								onChange={(vaultId) => onTarget(vault.id, vaultId)}
							/>
						))}
					</Lines>
				</>
			)}
			<SettingEnd>
				{isFromBefore && (
					<Button
						variant="quiet"
						className="-ml-3 mr-auto"
						onClick={onStartOver}
					>
						{m.import_start_over()}
					</Button>
				)}
				{isHeld ? (
					<Button
						variant="main"
						data-first-focus
						onClick={() => {
							setIsHolding(false);
							onGoOn();
						}}
					>
						{m.import_go_on()}
					</Button>
				) : (
					!isHandedOver && (
						<Button
							busy={isHolding && m.import_holding()}
							onClick={() => {
								setIsHolding(true);
								onHold();
							}}
						>
							{m.import_hold()}
						</Button>
					)
				)}
			</SettingEnd>
		</div>
	);
}

/** Two imports at once would bring everything twice. */
export function Elsewhere({ onBack }: { onBack: () => void }) {
	const { m } = useI18n();
	return (
		<div className={settingStack} data-testid="import-elsewhere">
			<SettingText role="status">
				<b>{m.import_elsewhere()}</b> {m.import_elsewhere_text()}
			</SettingText>
			<SettingEnd>
				<Button data-first-focus onClick={onBack}>
					{m.ui_back()}
				</Button>
			</SettingEnd>
		</div>
	);
}

export function Done({
	report: {
		importedCount,
		vaultCount,
		shortFormCount,
		failures,
		unclear,
		missingFiles,
	},
	isShared,
}: {
	report: ImportReport;
	/** Other people had these Vaults too. */
	isShared: boolean;
}) {
	const { m } = useI18n();
	const navigate = useNavigate();
	const isToShare = importedCount > 0 && (isShared || vaultCount > FEW);
	const missing = failures.reduce((sum, { count }) => sum + count, 0);
	const open = unclear.reduce((sum, { count }) => sum + count, 0);
	const toItems = () => navigate({ to: "/vaults" });
	return (
		<div className={settingStack} data-testid="import-done">
			{(importedCount > 0 || open === 0) && (
				<p
					role="status"
					className="mb-2 flex items-center gap-2.5 text-ink-soft"
				>
					{importedCount > 0 ? (
						<IconCircleCheck className="size-6 shrink-0 text-good" />
					) : (
						<IconCircleAlert className="size-6 shrink-0 text-danger-ink" />
					)}
					<b className="font-strong text-ink">
						{importedCount === 0
							? m.import_done_none()
							: importedCount === 1
								? m.import_done_one()
								: vaultCount === 1
									? m.import_done_vault({ count: formatNumber(importedCount) })
									: m.import_done({
											count: formatNumber(importedCount),
											vaults: vaultCount,
										})}
					</b>
					{shortFormCount > 0 && (
						<span>
							{shortFormCount === 1
								? m.import_done_short_form()
								: m.import_done_short_forms({ count: shortFormCount })}
						</span>
					)}
				</p>
			)}
			{missingFiles && (
				<SettingText role="alert">
					{m.import_file_failures({ count: missingFiles })}
				</SettingText>
			)}
			{missing > 0 && (
				<Left
					title={
						missing === 1
							? m.import_failed_one()
							: m.import_failed({ count: formatNumber(missing) })
					}
					text={m.import_failed_text()}
					counts={failures}
					testId="import-failures"
				/>
			)}
			{open > 0 && (
				<Left
					title={
						open === 1
							? m.import_unclear_one()
							: m.import_unclear({ count: formatNumber(open) })
					}
					text={m.import_unclear_text()}
					counts={unclear}
					testId="import-unclear"
				/>
			)}
			<ol className="grid gap-1 [counter-reset:step]">
				{isToShare && (
					<Next
						title={m.import_next_share()}
						text={m.import_next_share_text()}
						action={
							<Button
								variant="main"
								data-first-focus
								onClick={() => navigate({ to: "/team" })}
							>
								{m.import_to_team()}
							</Button>
						}
					/>
				)}
				{/* Until then the file is the only place where something is. */}
				{missing + open === 0 && !missingFiles && importedCount > 0 && (
					<Next
						title={m.import_next_delete()}
						text={m.import_next_delete_text()}
					/>
				)}
			</ol>
			<SettingEnd>
				<Button
					variant={isToShare ? "normal" : "main"}
					data-first-focus={!isToShare || undefined}
					onClick={toItems}
				>
					{m.import_to_items()}
				</Button>
			</SettingEnd>
		</div>
	);
}

/** Items that somebody has to look after, for each Vault of the file. */
function Left({
	title,
	text,
	counts,
	testId,
}: {
	title: string;
	text: string;
	counts: ImportReport["failures"];
	testId: string;
}) {
	const { m } = useI18n();
	return (
		<div
			role="alert"
			data-testid={testId}
			className="mb-1 rounded-in bg-well p-4 text-ink-soft text-small shadow-well"
		>
			<b className="block font-medium text-ink text-row">{title}</b>
			{text}
			<ul className="mt-1.5">
				{counts.map(({ name, count }) => (
					<li key={name}>
						{m.import_failed_in({ vault: name, count: formatNumber(count) })}
					</li>
				))}
			</ul>
		</div>
	);
}

/** What to do now, one after the other. */
const Next = ({
	title,
	text,
	action,
}: {
	title: string;
	text: string;
	action?: ReactNode;
}) => (
	<li className="flex min-h-15 items-center gap-3.5 border-t first:border-t-0 [counter-increment:step] before:grid before:size-6 before:shrink-0 before:place-items-center before:rounded-full before:bg-quiet-strong before:font-semibold before:text-tiny before:content-[counter(step)] phone:flex-wrap phone:py-3 phone:[&>button]:h-11 phone:[&>button]:w-full">
		<div className="min-w-0 flex-1 phone:basis-[70%]">
			<b className="font-medium">{title}</b>
			<span className="block text-pretty text-ink-quiet text-small">
				{text}
			</span>
		</div>
		{action}
	</li>
);
