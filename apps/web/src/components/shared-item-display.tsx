import { formatAddress } from "@bittery/shared/identity";
import type { SharedItemPayload } from "@bittery/shared/types";
import {
	Button,
	cn,
	copyWithToast,
	Input,
	Label,
	phoneNumberLabel,
} from "@bittery/ui";
import {
	IconCopy as Copy,
	IconExternalLink as ExternalLink,
	IconEye as Eye,
	IconEyeOff as EyeOff,
} from "@bittery/ui/icons";
import { useId, useState } from "react";
import { useI18n } from "@/providers/i18n-provider";

type Messages = ReturnType<typeof useI18n>["m"];

interface SharedValue {
	label: string;
	value: string;
	/** A secret starts hidden, a link can be opened, and a text can have several lines. */
	kind?: "secret" | "link" | "text";
}

/** The page shows both above the values. */
type Heading = "title" | "category";

/**
 * How each shared field is shown, in the order of the page. Whoever shares an Item believes that all of
 * it arrives, so a field without an entry fails the type check.
 */
const FIELDS: {
	[Name in Exclude<keyof SharedItemPayload, Heading>]-?: (
		value: NonNullable<SharedItemPayload[Name]>,
		m: Messages,
	) => SharedValue | SharedValue[];
} = {
	url: (value, m) => ({
		label: m.vaults_detail_items_detail_login_field_website(),
		value,
		kind: "link",
	}),
	urls: (urls, m) =>
		urls.map((value) => ({
			label: m.vaults_detail_items_detail_login_field_additional_websites(),
			value,
			kind: "link",
		})),
	username: (value, m) => ({
		label: m.vaults_detail_items_detail_login_field_username(),
		value,
	}),
	password: (value, m) => ({
		label: m.vaults_detail_items_detail_login_field_password(),
		value,
		kind: "secret",
	}),
	cardholderName: (value, m) => ({
		label: m.vaults_detail_items_detail_credit_card_field_cardholder_name(),
		value,
	}),
	cardNumber: (value, m) => ({
		label: m.vaults_detail_items_detail_credit_card_field_card_number(),
		value,
		kind: "secret",
	}),
	expiryDate: (value, m) => ({
		label: m.vaults_detail_items_detail_credit_card_field_expiry_date(),
		value,
	}),
	cvv: (value, m) => ({
		label: m.vaults_detail_items_detail_credit_card_field_cvv(),
		value,
		kind: "secret",
	}),
	pin: (value, m) => ({
		label: m.vaults_detail_items_detail_credit_card_field_pin(),
		value,
		kind: "secret",
	}),
	billingAddress: (value, m) => ({
		label: m.vaults_detail_items_detail_credit_card_field_billing_address(),
		value,
	}),
	firstName: (value, m) => ({
		label: m.vaults_detail_items_form_identity_field_first_name(),
		value,
	}),
	middleName: (value, m) => ({
		label: m.vaults_detail_items_form_identity_field_middle_name(),
		value,
	}),
	lastName: (value, m) => ({
		label: m.vaults_detail_items_form_identity_field_last_name(),
		value,
	}),
	dateOfBirth: (value, m) => ({
		label: m.vaults_detail_items_form_identity_field_date_of_birth(),
		value,
	}),
	email: (value, m) => ({
		label: m.vaults_detail_items_form_identity_field_email(),
		value,
	}),
	phoneNumbers: (numbers, m) =>
		numbers.map(({ label, number }) => ({
			label: phoneNumberLabel(label, m),
			value: number,
		})),
	addresses: (addresses, m) =>
		addresses.map((address) => ({
			label: m.vaults_detail_items_copy_label_address(),
			value: formatAddress(address),
		})),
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
	identityCardNumber: (value, m) => ({
		label: m.vaults_detail_items_form_identity_field_identity_card_number(),
		value,
		kind: "secret",
	}),
	totpSecret: (value, m) => ({
		label: m.share_access_item_field_totp_secret(),
		value,
	}),
	totpIssuer: (value, m) => ({
		label: m.vaults_detail_items_form_totp_field_service(),
		value,
	}),
	totpAccountName: (value, m) => ({
		label: m.vaults_detail_items_form_totp_field_account(),
		value,
	}),
	totpAlgorithm: (value, m) => ({
		label: m.vaults_detail_items_totp_settings_field_algorithm(),
		value,
	}),
	totpDigits: (value, m) => ({
		label: m.vaults_detail_items_totp_settings_field_digits(),
		value: String(value),
	}),
	totpPeriod: (value, m) => ({
		label: m.vaults_detail_items_totp_settings_field_period(),
		value: `${value}s`,
	}),
	customFields: (fields, m) =>
		fields.map(({ label, value, type }) => ({
			label: label || m.vaults_detail_items_form_login_section_custom_fields(),
			value,
			kind:
				type === "password" ? "secret" : type === "url" ? "link" : undefined,
		})),
	note: (value, m) => ({
		label: m.ext_detail_label_note(),
		value,
		kind: "text",
	}),
	notes: (value, m) => ({
		label: m.vaults_detail_items_form_field_notes_label(),
		value,
		kind: "text",
	}),
};

/** Everything that was shared. */
export function SharedItemDisplay({ item }: { item: SharedItemPayload }) {
	const { m } = useI18n();
	const names = Object.keys(FIELDS) as (keyof typeof FIELDS)[];
	const values = names.flatMap((name) => {
		const value = item[name];
		// The table pairs each name with its own type, which TypeScript cannot follow through a loop.
		const show = FIELDS[name] as (
			value: unknown,
			m: Messages,
		) => SharedValue | SharedValue[];
		return value === undefined || value === null ? [] : show(value, m);
	});

	return (
		<div className="space-y-4">
			{values
				.filter(({ value }) => value !== "")
				.map((shared, index) => (
					<SharedField key={index} {...shared} />
				))}
		</div>
	);
}

/** Somebody else wrote this address. Only a website opens from it. */
function websiteAddress(value: string): string | null {
	const address = value.includes("://") ? value : `https://${value}`;
	return /^https?:/i.test(address) && URL.canParse(address) ? address : null;
}

/** One value the recipient can copy. */
function SharedField({ label, value, kind }: SharedValue) {
	const { m } = useI18n();
	const id = useId();
	const [isShown, setIsShown] = useState(kind !== "secret");
	const website = kind === "link" ? websiteAddress(value) : null;

	if (kind === "text")
		return (
			<div className="space-y-1">
				<Label className="text-muted-foreground text-xs">{label}</Label>
				<div className="rounded-lg border bg-muted/50 p-4">
					<pre className="whitespace-pre-wrap font-sans text-sm">{value}</pre>
				</div>
			</div>
		);

	return (
		<div className="space-y-1">
			<Label htmlFor={id} className="text-muted-foreground text-xs">
				{label}
			</Label>
			<div className="flex gap-2">
				<Input
					id={id}
					type={isShown ? "text" : "password"}
					value={value}
					readOnly
					className={cn("flex-1", kind === "secret" && "font-mono")}
				/>
				{kind === "secret" && (
					<Button
						size="icon"
						variant="outline"
						onClick={() => setIsShown(!isShown)}
						aria-label={
							isShown
								? m.vaults_detail_items_detail_action_hide_field({ label })
								: m.vaults_detail_items_detail_action_show_field({ label })
						}
					>
						{isShown ? (
							<EyeOff className="h-4 w-4" />
						) : (
							<Eye className="h-4 w-4" />
						)}
					</Button>
				)}
				<Button
					size="icon"
					variant="outline"
					onClick={() => copyWithToast(value, label, m)}
					aria-label={m.vaults_detail_items_detail_action_copy_field({ label })}
				>
					<Copy className="h-4 w-4" />
				</Button>
				{website && (
					<Button
						size="icon"
						variant="outline"
						onClick={() =>
							window.open(website, "_blank", "noopener,noreferrer")
						}
						aria-label={m.vaults_detail_items_detail_action_open_field({
							label,
						})}
					>
						<ExternalLink className="h-4 w-4" />
					</Button>
				)}
			</div>
		</div>
	);
}
