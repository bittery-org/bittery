import { errorText } from "@bittery/client-runtime/presentation";
import { useI18n } from "@bittery/i18n/react";
import { formatAddress } from "@bittery/shared/identity";
import {
	Button,
	CopySign,
	cn,
	HiddenSecret,
	IconButton,
	Secret,
	useCopied,
} from "@bittery/ui";
import {
	IconDownload,
	IconEye,
	IconEyeOff,
	IconRestore,
} from "@bittery/ui/icons";
import { type ReactNode, useState } from "react";
import { useToast } from "../frame/messages";
import { usePlatform } from "../platform";
import { useRuntimeItemAttachments } from "../runtime/use-runtime-item-attachments";
import { useUpdateItem } from "../runtime/use-runtime-item-mutations";
import { birthdayWord } from "./birthday";
import { CopyClock } from "./copy-clock";
import { placeOf, useCopy } from "./copying";
import { formatFileSize } from "./file-size";
import type { Item } from "./items-provider";
import { phoneLabel } from "./phone-label";
import { fullName, stepsOf } from "./steps";
import { longDate } from "./time-word";
import { reportItemEdit } from "./use-item-editor";

interface Value {
	label: string;
	text: string;
	isSecret?: boolean;
	isLong?: boolean;
}

/** Everything else, in the same two columns: what it is called, and what it says. */
export function ItemValues({
	item,
	isShown,
	onToggleShown,
	canWrite,
}: {
	item: Item;
	isShown: boolean;
	onToggleShown: () => void;
	canWrite: boolean;
}) {
	const values = useValues(item);
	const isEyeAbove = stepsOf(item).some(
		({ name, isSecret }) => isSecret && name !== "code" && name !== "note",
	);
	const firstSecret = isEyeAbove
		? undefined
		: values.find(({ isSecret }) => isSecret);
	const { m } = useI18n();
	const passkeys = item.passkeys ?? [];
	return (
		<div className="-mx-inset mt-2.5 empty:hidden phone:mx-0 phone:mt-3">
			{item.notes && item.category !== "secure-note" && (
				<PlainLine label={m.item_value_note()} isLong>
					<p className="max-w-136 whitespace-pre-line text-pretty leading-5.5 phone:leading-6">
						{item.notes}
					</p>
				</PlainLine>
			)}
			{values.map((value) => (
				<ValueLine
					key={value.label + value.text}
					item={item}
					value={value}
					isShown={isShown}
					onToggleShown={value === firstSecret ? onToggleShown : undefined}
				/>
			))}
			{passkeys.length > 0 && <Passkeys passkeys={passkeys} />}
			{(item.attachments?.length ?? 0) > 0 && <Files item={item} />}
			{(item.passwordHistory?.length ?? 0) > 0 && (
				<EarlierPasswords item={item} isShown={isShown} canWrite={canWrite} />
			)}
		</div>
	);
}

function useValues(item: Item): Value[] {
	const { m } = useI18n();
	const value = (
		label: string,
		text: string | undefined,
		more: Partial<Value> = {},
	): Value[] => (text ? [{ label, text, ...more }] : []);
	const custom = (item.customFields ?? []).flatMap((field) =>
		value(field.label || m.item_value_field(), field.value, {
			isSecret: field.type === "password",
		}),
	);
	switch (item.category) {
		case "login":
			return [
				...item.urls.flatMap((url) => value(m.item_value_website(), url)),
				...custom,
			];
		case "credit-card":
			return [
				...value(m.item_value_pin(), item.pin, { isSecret: true }),
				...value(m.item_value_holder(), item.cardholderName),
				...value(m.item_value_billing_address(), item.billingAddress, {
					isLong: true,
				}),
				...custom,
			];
		case "identity":
			return [
				// With an address the name stands above it, as on a letter.
				...(item.addresses?.length
					? []
					: value(m.item_value_name(), fullName(item))),
				...value(
					m.item_value_birthday(),
					item.dateOfBirth && birthdayWord(item.dateOfBirth),
				),
				...(item.phoneNumbers ?? []).flatMap(({ label, number }) =>
					value(phoneLabel(label) || m.item_value_phone(), number),
				),
				...value(m.item_value_email(), item.email),
				...value(m.item_value_ssn(), item.ssn, { isSecret: true }),
				...value(m.item_value_id_card(), item.identityCardNumber, {
					isSecret: true,
				}),
				...value(m.item_value_passport(), item.passportNumber, {
					isSecret: true,
				}),
				...value(m.item_value_license(), item.driversLicense, {
					isSecret: true,
				}),
				...(item.addresses ?? []).slice(1).flatMap((address) =>
					value(m.item_value_another_address(), formatAddress(address), {
						isLong: true,
					}),
				),
				...custom,
			];
		case "totp":
			return [
				...value(m.item_value_account(), item.totpAccountName),
				...value(
					m.item_value_issuer(),
					item.totpIssuer === item.title ? undefined : item.totpIssuer,
				),
				...custom,
			];
		case "secure-note":
			return custom;
	}
}

const line =
	"group/value relative flex min-h-9 items-center rounded-in pr-1.5 pl-inset transition-colors before:absolute before:inset-x-inset before:top-0 before:h-px before:bg-line first:before:hidden phone:min-h-15 phone:rounded-none phone:pr-0 phone:pl-4 phone:before:right-0 phone:before:left-4";
const words =
	"grid min-w-0 flex-1 grid-cols-[var(--spacing-label)_minmax(0,1fr)] items-center py-2 phone:grid-cols-1";
const word =
	"text-ink-quiet text-small phone:flex phone:gap-2.5 phone:leading-5";

function ValueLine({
	item,
	value: { label, text, isSecret = false, isLong },
	isShown,
	onToggleShown,
}: {
	item: Item;
	value: Value;
	isShown: boolean;
	/** The eye stands at the first secret. It shows all of them. */
	onToggleShown?: () => void;
}) {
	const { m } = useI18n();
	const { copyValue } = useCopy();
	const place = placeOf(item, label);
	const copied = useCopied(place);
	const copy = () => void copyValue(item, text, label, place, isSecret);
	return (
		<div
			className={cn(
				line,
				"overflow-hidden hover:bg-hover hover:before:opacity-0 [div:hover+&]:before:opacity-0",
			)}
		>
			<button
				type="button"
				tabIndex={-1}
				aria-hidden
				onClick={copy}
				className="absolute inset-0"
			/>
			<div className={cn(words, isLong && "items-start")}>
				<span className={cn(word, "grid")}>
					{label}
					<CopyClock place={place} />
				</span>
				<span
					className={cn(
						"pointer-events-none relative text-value leading-5 [overflow-wrap:anywhere]",
						isLong && "max-w-136 whitespace-pre-line leading-5.5",
					)}
				>
					{!isSecret ? (
						text
					) : isShown ? (
						<Secret className="text-small leading-5">{text}</Secret>
					) : (
						<HiddenSecret />
					)}
				</span>
			</div>
			{onToggleShown && (
				<IconButton
					label={isShown ? m.ui_hide() : m.ui_show()}
					onClick={onToggleShown}
					className="relative text-ink-quiet"
				>
					{isShown ? <IconEyeOff /> : <IconEye />}
				</IconButton>
			)}
			<button
				type="button"
				aria-label={m.item_copy_step({ label })}
				onClick={copy}
				{...copied}
				className="group/copy relative flex h-tap shrink-0 items-center gap-1.5 rounded-full px-2 font-medium text-ink-quiet text-small transition-colors focus-visible:text-ink group-hover/value:text-ink data-copied:text-ink phone:size-11 phone:justify-center phone:[&>span]:text-[1.125rem]"
			>
				<span className="hidden group-hover/value:inline group-focus-visible/copy:inline group-data-copied/copy:inline phone:hidden!">
					{copied["data-copied"] ? m.ui_copied() : m.item_copy()}
				</span>
				<CopySign />
			</button>
		</div>
	);
}

/** A line that says something and has nothing to copy as a whole. */
function PlainLine({
	label,
	isLong = false,
	children,
}: {
	label: string;
	isLong?: boolean;
	children: ReactNode;
}) {
	return (
		<div className={cn(line, "pr-inset")}>
			<div className={cn(words, isLong && "items-start", "phone:py-2.5")}>
				<span className={word}>{label}</span>
				<div className="min-w-0 text-value leading-5">{children}</div>
			</div>
		</div>
	);
}

/** Bittery shows where they belong. Only a browser can use them. */
function Passkeys({ passkeys }: { passkeys: NonNullable<Item["passkeys"]> }) {
	const { m } = useI18n();
	return (
		<PlainLine label={m.item_value_passkey()} isLong={passkeys.length > 1}>
			<ul>
				{passkeys.map((passkey) => (
					<li key={passkey.credentialId}>
						{passkey.rpName || passkey.rpId}
						<small className="ml-2 text-ink-quiet text-small">
							{passkey.userName}
						</small>
					</li>
				))}
			</ul>
		</PlainLine>
	);
}

function Files({ item }: { item: Item }) {
	const { m } = useI18n();
	const toast = useToast();
	const { openFile } = usePlatform();
	const { attachments, download } = useRuntimeItemAttachments(item);
	const [loadingId, setLoadingId] = useState<string | null>(null);
	const load = async (attachment: (typeof attachments)[number]) => {
		setLoadingId(attachment.id);
		try {
			const { bytes, fileName } = await download.mutateAsync(attachment);
			await openFile(bytes, fileName);
		} catch (error) {
			toast.error(errorText(error));
		} finally {
			setLoadingId(null);
		}
	};
	return (
		<PlainLine
			label={
				attachments.length === 1 ? m.item_value_file() : m.item_value_files()
			}
			isLong={attachments.length > 1}
		>
			<ul className="-my-1.5 grid phone:my-0 phone:gap-1.5">
				{attachments.map((attachment) => (
					<li
						key={attachment.id}
						data-testid="card-file"
						data-attachment-id={attachment.id}
						className="flex min-h-tap items-center justify-between gap-2 phone:min-h-10"
					>
						<span className="min-w-0 [overflow-wrap:anywhere]">
							{attachment.name}
							<small className="ml-2 whitespace-nowrap text-ink-quiet text-small">
								{formatFileSize(attachment.fileSize)}
							</small>
						</span>
						<IconButton
							label={m.item_file_download({ name: attachment.name ?? "" })}
							disabled={loadingId === attachment.id}
							onClick={() => void load(attachment)}
							className="-mr-1.5 text-ink-quiet phone:mr-0 phone:size-11"
						>
							<IconDownload />
						</IconButton>
					</li>
				))}
			</ul>
		</PlainLine>
	);
}

function EarlierPasswords({
	item,
	isShown,
	canWrite,
}: {
	item: Item;
	isShown: boolean;
	canWrite: boolean;
}) {
	const { m } = useI18n();
	const toast = useToast();
	const updateItem = useUpdateItem();
	const [isOpen, setIsOpen] = useState(false);
	const earlier = item.passwordHistory ?? [];
	const restore = async (password: string) => {
		try {
			const edit = await updateItem.mutateAsync({
				item: item.projection,
				data: { password },
			});
			reportItemEdit(
				toast,
				edit,
				m.item_earlier_restored(),
				m.unsaved_status(),
			);
		} catch (error) {
			toast.error(errorText(error));
		}
	};
	return (
		<PlainLine label={m.item_value_earlier()} isLong={isOpen}>
			{isOpen ? (
				<ul className="-my-1.5 grid gap-1.5 phone:my-0 phone:gap-0">
					{earlier.map((entry) => (
						<li
							key={entry.changedAt + entry.password}
							className="flex min-h-tap items-center justify-between gap-2 phone:min-h-10"
						>
							<span className="inline-flex min-w-0 items-center gap-2">
								{isShown ? (
									<Secret className="text-small leading-5">
										{entry.password}
									</Secret>
								) : (
									<HiddenSecret />
								)}
								<small className="whitespace-nowrap text-ink-quiet text-small">
									{m.item_earlier_until({
										date: longDate(entry.changedAt),
									})}
								</small>
							</span>
							{canWrite && (
								<IconButton
									label={m.item_earlier_restore()}
									disabled={updateItem.isPending}
									onClick={() => void restore(entry.password)}
									className="-mr-1.5 text-ink-quiet phone:mr-0 phone:size-11"
								>
									<IconRestore />
								</IconButton>
							)}
						</li>
					))}
				</ul>
			) : (
				<Button
					variant="link"
					aria-expanded={false}
					onClick={() => setIsOpen(true)}
					className="font-quiet text-ink-quiet text-value hover:text-ink"
				>
					{earlier.length === 1
						? m.item_earlier_show_one()
						: m.item_earlier_show({ count: earlier.length })}
				</Button>
			)}
		</PlainLine>
	);
}
