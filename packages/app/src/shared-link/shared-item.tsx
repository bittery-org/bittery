import { useI18n } from "@bittery/i18n/react";
import { formatExpiryDate } from "@bittery/shared/credit-card";
import type { SharedItemPayload } from "@bittery/shared/types";
import {
	Button,
	ColoredSecret,
	CopyButton,
	CopySign,
	cn,
	copyText,
	HiddenSecret,
	IconButton,
	Tile,
	toast,
	useCopied,
} from "@bittery/ui";
import { IconArrowUpRight, IconEye, IconEyeOff } from "@bittery/ui/icons";
import { type ReactNode, useEffect, useRef, useState } from "react";
import { CodeRing } from "../items/code-ring";
import { itemSigns } from "../items/item-tile";
import { useOneTimeCode } from "../items/one-time-code";
import { phoneLabel } from "../items/phone-label";
import { fullName } from "../items/steps";

type Messages = ReturnType<typeof useI18n>["m"];

interface Row {
	label: string;
	value: string;
	/** A secret starts hidden, a link can be opened, and a text can have several lines. */
	kind?: "secret" | "link" | "text";
	/** What is copied, if it is not what stands there. */
	copies?: string;
	/** All there is, so nobody needs to read what it is called. */
	isAlone?: boolean;
}

/** The sheet shows them above the rows. */
type Heading = "title" | "category";

const DEFAULT_CODE = { algorithm: "SHA1", digits: 6, period: 30 };

/** What everybody knows about an address needs no room. Copied is all of it. */
const website = (value: string, m: Messages): Row => ({
	label: m.item_value_website(),
	value: value.replace(/^https?:\/\//i, "").replace(/\/$/, ""),
	copies: value,
	kind: "link",
});

/** With an address the name stands above it, as on a letter. */
const nameRow = (item: SharedItemPayload, m: Messages): Row[] =>
	item.addresses?.length
		? []
		: [{ label: m.item_value_name(), value: fullName(item) }];

/**
 * How each shared field is shown, in the order of the sheet. Whoever shares an Item believes that all of
 * it arrives, so a field without an entry fails the type check.
 */
const ROWS: {
	[Name in Exclude<keyof SharedItemPayload, Heading>]-?: (
		value: NonNullable<SharedItemPayload[Name]>,
		m: Messages,
		item: SharedItemPayload,
	) => Row | Row[];
} = {
	username: (value, m) => ({ label: m.item_step_username(), value }),
	password: (value, m) => ({
		label: m.item_step_password(),
		value,
		kind: "secret",
	}),
	url: (value, m) => website(value, m),
	urls: (urls, m) => urls.map((value) => website(value, m)),
	cardNumber: (value, m) => ({
		label: m.item_step_number(),
		value,
		copies: value.replace(/\s/g, ""),
		kind: "secret",
	}),
	expiryDate: (value, m) => ({
		label: m.item_step_expiry(),
		value: formatExpiryDate(value).replace("/", " / "),
		copies: formatExpiryDate(value),
	}),
	cvv: (value, m) => ({ label: m.item_step_cvv(), value, kind: "secret" }),
	cardholderName: (value, m) => ({ label: m.item_value_holder(), value }),
	billingAddress: (value, m) => ({
		label: m.item_value_billing_address(),
		value,
		kind: "text",
	}),
	firstName: (_, m, item) => nameRow(item, m),
	middleName: (_, m, item) => (item.firstName ? [] : nameRow(item, m)),
	lastName: (_, m, item) =>
		item.firstName || item.middleName ? [] : nameRow(item, m),
	addresses: (addresses, m, item) =>
		addresses.map((address, at) => ({
			label: m.item_step_postal_address(),
			value: [
				at === 0 && fullName(item),
				address.street,
				[address.zip, address.city].filter(Boolean).join(" "),
				[address.state, address.country].filter(Boolean).join(", "),
			]
				.filter(Boolean)
				.join("\n"),
			kind: "text",
		})),
	dateOfBirth: (value, m) => ({ label: m.item_value_birthday(), value }),
	phoneNumbers: (numbers) =>
		numbers.map(({ label, number }) => ({
			label: phoneLabel(label),
			value: number,
		})),
	email: (value, m) => ({ label: m.item_value_email(), value }),
	ssn: (value, m) => ({
		label: m.vaults_detail_items_form_identity_field_social_security_number(),
		value,
		kind: "secret",
	}),
	passportNumber: (value, m) => ({
		label: m.vaults_detail_items_form_identity_field_passport_number(),
		value,
		kind: "secret",
	}),
	driversLicense: (value, m) => ({
		label: m.vaults_detail_items_form_identity_field_drivers_license(),
		value,
		kind: "secret",
	}),
	totpIssuer: (value, m, item) =>
		value === item.title
			? []
			: { label: m.vaults_detail_items_form_totp_field_service(), value },
	totpAccountName: (value, m) => ({ label: m.item_step_username(), value }),
	// The code itself runs above. This is for whoever wants it in an app of their own.
	totpSecret: (value, m) => ({
		label: m.share_page_code_key(),
		value,
		kind: "secret",
	}),
	totpAlgorithm: (value, m) =>
		value === DEFAULT_CODE.algorithm
			? []
			: { label: m.vaults_detail_items_totp_settings_field_algorithm(), value },
	totpDigits: (value, m) =>
		value === DEFAULT_CODE.digits
			? []
			: {
					label: m.vaults_detail_items_totp_settings_field_digits(),
					value: String(value),
				},
	totpPeriod: (value, m) =>
		value === DEFAULT_CODE.period
			? []
			: {
					label: m.vaults_detail_items_totp_settings_field_period(),
					value: `${value} s`,
				},
	customFields: (fields, m) =>
		fields.map(({ label, value, type }) => ({
			label: label || m.vaults_detail_items_form_login_section_custom_fields(),
			value,
			kind:
				type === "password" ? "secret" : type === "url" ? "link" : undefined,
		})),
	note: (value, m) => ({
		label: m.item_step_note(),
		value,
		kind: "text",
		isAlone: true,
	}),
	notes: (value, m) => ({ label: m.item_step_note(), value, kind: "text" }),
};

type Main = "password" | "cardNumber" | "code" | null;

/** What somebody came for. It stands large, with a button of its own. */
function mainOf(item: SharedItemPayload): Main {
	if (item.password) return "password";
	if (item.cardNumber) return "cardNumber";
	return item.category === "totp" && item.totpSecret ? "code" : null;
}

function rowsOf(item: SharedItemPayload, main: Main, m: Messages): Row[] {
	return (Object.keys(ROWS) as (keyof typeof ROWS)[])
		.filter((name) => name !== main)
		.flatMap((name) => {
			const value = item[name];
			// The table pairs each name with its own type, which TypeScript cannot follow through a loop.
			const show = ROWS[name] as (
				value: unknown,
				m: Messages,
				item: SharedItemPayload,
			) => Row | Row[];
			return value === undefined || value === null ? [] : show(value, m, item);
		})
		.filter(({ value }) => value !== "");
}

/** Everything that was shared. */
export function SharedItem({
	item,
	until,
	opensOnce,
}: {
	item: SharedItemPayload;
	/** Until when the link opens, in words. */
	until: string | null;
	/** This is the only time it is shown. */
	opensOnce: boolean;
}) {
	const { m } = useI18n();
	const heading = useRef<HTMLHeadingElement>(null);
	useEffect(() => heading.current?.focus({ preventScroll: true }), []);
	const main = mainOf(item);
	const rows = rowsOf(item, main, m);
	const Sign = itemSigns[item.category];
	return (
		<div data-testid="shared-item">
			<header className="flex items-center gap-3.5 px-6 pt-6 pb-4 phone:px-5 phone:pt-5">
				<Tile
					name={item.title}
					sign={Sign && <Sign />}
					className="size-12 text-[1.25rem]"
				/>
				<div className="min-w-0">
					<h1
						ref={heading}
						tabIndex={-1}
						className="font-semibold text-title leading-[1.2] tracking-hero outline-none [overflow-wrap:anywhere]"
					>
						{item.title}
					</h1>
					{until && !opensOnce && (
						<p className="mt-0.5 text-ink-quiet text-small">
							{m.share_page_until({ date: until })}
						</p>
					)}
				</div>
			</header>
			{opensOnce && (
				<p className="mx-6 mb-4 text-ink-soft text-small phone:mx-5">
					<b className="font-semibold text-ink">{m.share_page_now()}</b>{" "}
					{m.share_page_now_text()}
				</p>
			)}
			{main === "code" ? (
				<MainCode item={item} />
			) : (
				main && <MainSecret name={main} value={item[main] ?? ""} />
			)}
			<div className="pt-2 pr-4 pb-4 pl-6 phone:pt-1.5 phone:pr-3 phone:pb-3 phone:pl-5">
				{main !== "code" && item.totpSecret && <CodeRow item={item} />}
				{rows.map((row, at) => (
					<SharedRow
						// biome-ignore lint/suspicious/noArrayIndexKey: the rows of a shared Item never change
						key={at}
						{...row}
						label={
							row.kind === "link" && rows[at + 1]?.label === row.label
								? m.item_value_websites()
								: row.label
						}
						place={`shared-${at}`}
						// Several websites are one thing: the word stands once.
						isMore={row.kind === "link" && rows[at - 1]?.label === row.label}
					/>
				))}
			</div>
		</div>
	);
}

function useCopyShared() {
	const { m } = useI18n();
	return (text: string, label: string, place: string, isSecret: boolean) =>
		void copyText(text, {
			place,
			isSecret,
			announcement: isSecret
				? m.item_copied_secret({ label })
				: m.item_copied({ label }),
		}).catch(() => toast.error(m.vaults_detail_items_copy_toast_failed()));
}

const mainBox = "mx-3 grid gap-2 rounded-in bg-well p-3.5 shadow-well";
const mainButton = "h-11 text-value phone:h-12 phone:text-row";

function MainSecret({
	name,
	value,
}: {
	name: "password" | "cardNumber";
	value: string;
}) {
	const { m } = useI18n();
	const copy = useCopyShared();
	const [isShown, setIsShown] = useState(false);
	const isPassword = name === "password";
	const label = isPassword ? m.item_step_password() : m.item_step_number();
	return (
		<div className={mainBox} data-testid="shared-main">
			<span className="text-ink-quiet text-small">{label}</span>
			<div className="flex min-h-9 items-center font-medium font-mono text-big leading-7 [font-feature-settings:'zero'] [overflow-wrap:anywhere]">
				{isShown ? (
					<span className="select-all">
						{isPassword ? <ColoredSecret>{value}</ColoredSecret> : value}
					</span>
				) : isPassword ? (
					<HiddenSecret size="big" />
				) : (
					<span role="img" aria-label={m.ui_ends_in({ end: value.slice(-4) })}>
						•••• •••• •••• {value.slice(-4)}
					</span>
				)}
			</div>
			<div className="mt-1.5 flex gap-2">
				<CopyButton
					variant="main"
					place="shared-main"
					aria-label={m.item_copy_step({ label })}
					onClick={() =>
						copy(
							isPassword ? value : value.replace(/\s/g, ""),
							label,
							"shared-main",
							true,
						)
					}
					className={cn(mainButton, "flex-[1.6]")}
				>
					{m.item_copy()}
				</CopyButton>
				<Button
					onClick={() => setIsShown(!isShown)}
					className={cn(mainButton, "flex-1")}
				>
					{isShown ? m.ui_hide() : m.ui_show()}
				</Button>
			</div>
		</div>
	);
}

function MainCode({ item }: { item: SharedItemPayload }) {
	const { m } = useI18n();
	const copy = useCopyShared();
	const code = useOneTimeCode(item);
	const label = m.item_step_code();
	return (
		<div className={mainBox} data-testid="shared-main">
			<span className="flex justify-between text-ink-quiet text-small">
				{label}
				{code && <CodeRing period={item.totpPeriod} />}
			</span>
			<div className="flex min-h-9 items-center gap-2 font-semibold text-[1.875rem] leading-9 tabular-nums tracking-key">
				{code ? (
					code.map((half, at) => <span key={at === 0 ? "a" : "b"}>{half}</span>)
				) : (
					<span className="font-normal text-row text-danger-ink">
						{m.item_code_broken()}
					</span>
				)}
			</div>
			{code && (
				<CopyButton
					variant="main"
					place="shared-main"
					onClick={() => copy(code.join(""), label, "shared-main", true)}
					className={cn(mainButton, "mt-1.5")}
				>
					{m.item_copy()}
				</CopyButton>
			)}
		</div>
	);
}

function CodeRow({ item }: { item: SharedItemPayload }) {
	const { m } = useI18n();
	const code = useOneTimeCode(item);
	if (!code) return null;
	return (
		<SharedRow
			label={m.item_step_code()}
			value={code.join("")}
			place="shared-code"
			isMore={false}
		>
			<span className="flex items-center gap-3 tabular-nums">
				{code.join(" ")}
				<CodeRing period={item.totpPeriod} />
			</span>
		</SharedRow>
	);
}

/** Somebody else wrote this address. Only a website opens from it. */
function websiteOf(value: string): string | null {
	const address = value.includes("://") ? value : `https://${value}`;
	return /^https?:/i.test(address) && URL.canParse(address) ? address : null;
}

const sign =
	"size-10 phone:row-span-2 phone:row-start-1 phone:size-11 phone:self-center";

/** One value that the recipient can copy. */
function SharedRow({
	label,
	value,
	kind,
	copies = value,
	isAlone = false,
	place,
	isMore,
	children,
}: Row & {
	place: string;
	/** It belongs to the row above. */
	isMore: boolean;
	children?: ReactNode;
}) {
	const { m } = useI18n();
	const copy = useCopyShared();
	const copied = useCopied(place);
	const [isShown, setIsShown] = useState(false);
	const isHidden = kind === "secret" && !isShown;
	const website = kind === "link" ? websiteOf(copies) : null;
	return (
		<div
			data-testid="shared-row"
			data-label={label}
			className={cn(
				"group/copy grid min-h-12 grid-cols-[8.5rem_minmax(0,1fr)_auto_auto] items-center phone:min-h-0 phone:grid-cols-[minmax(0,1fr)_auto_auto] phone:py-2.5",
				isMore ? "phone:pt-0" : "not-first:border-t",
				kind === "text" && "items-start",
				isAlone && "grid-cols-[0_minmax(0,1fr)_auto_auto]",
			)}
		>
			<span
				className={cn(
					"text-ink-quiet text-small phone:col-start-1 phone:row-start-1 phone:text-tiny",
					kind === "text" && "py-2.5 leading-5.5 phone:py-0",
					isMore && "phone:hidden",
					isAlone && "sr-only",
				)}
			>
				{!isMore && label}
			</span>
			<span
				className={cn(
					"col-start-2 py-2.5 leading-5.5 [overflow-wrap:anywhere] phone:col-start-1 phone:py-0",
					isMore || isAlone ? "phone:row-start-1" : "phone:row-start-2",
					kind === "text" && "whitespace-pre-wrap",
					kind === "secret" && isShown && "font-mono",
				)}
			>
				{children ??
					(isHidden ? (
						<span role="img" aria-label={m.ui_hidden()}>
							••••••
						</span>
					) : (
						value
					))}
			</span>
			{kind === "secret" && (
				<IconButton
					label={
						isShown
							? m.vaults_detail_items_detail_action_hide_field({ label })
							: m.vaults_detail_items_detail_action_show_field({ label })
					}
					onClick={() => setIsShown(!isShown)}
					className={cn(sign, "col-start-3 phone:col-start-2")}
				>
					{isShown ? <IconEyeOff /> : <IconEye />}
				</IconButton>
			)}
			{website && (
				<a
					href={website}
					target="_blank"
					rel="noopener noreferrer"
					aria-label={m.share_page_open_website({ website: value })}
					className={cn(
						sign,
						"col-start-3 grid place-items-center rounded-full text-ink-soft transition-colors hover:bg-quiet-strong hover:text-ink phone:col-start-2",
					)}
				>
					<IconArrowUpRight />
				</a>
			)}
			<IconButton
				{...copied}
				label={m.item_copy_step({ label })}
				onClick={() =>
					copy(copies, label, place, kind === "secret" || Boolean(children))
				}
				className={cn(
					sign,
					"group/copy col-start-4 data-copied:text-good phone:col-start-3",
					kind === "text" && "mt-2 phone:mt-0 phone:self-start",
				)}
			>
				<CopySign />
			</IconButton>
		</div>
	);
}
