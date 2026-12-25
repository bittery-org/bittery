import { useI18n } from "@bittery/i18n/react";
import type { Address, PhoneNumber } from "@bittery/shared/identity";
import {
	AddressInput,
	Button,
	cn,
	FieldGroup,
	GroupedInput,
	Input,
	Menu,
	MenuChoice,
	MenuContent,
	MenuTrigger,
	SecretInput,
} from "@bittery/ui";
import { IconChevronDown } from "@bittery/ui/icons";
import { asBirthday } from "../birthday";
import { phoneLabel } from "../phone-label";
import type { Draft, OptionalLine } from "./draft";
import { EntryLine, OptionalLineOf, useProblem, useText } from "./lines";
import { useEntry } from "./use-entry-form";

/** Who somebody is, in the order in which a form asks for it. */
export function IdentityLines() {
	const { m } = useI18n();
	const { draft } = useEntry();
	const first = useText("firstName");
	const last = useText("lastName");
	return (
		<>
			<FieldGroup label={m.form_person()}>
				<div className="grid flex-1 grid-cols-2 gap-1.5">
					<Input
						{...first}
						aria-label={m.form_first_name()}
						placeholder={m.form_first_name()}
					/>
					<Input
						{...last}
						aria-label={m.form_last_name()}
						placeholder={m.form_last_name()}
					/>
				</div>
			</FieldGroup>
			<OptionalText line="middleName" label={m.form_middle_name()} />
			{draft.addresses.map((address, index) => (
				<AddressLine key={address.id} address={address} isFirst={index === 0} />
			))}
			<BirthdayLine />
			{draft.phones.map((phone) => (
				<PhoneLine key={phone.id} phone={phone} />
			))}
			<OptionalText
				line="email"
				label={m.item_value_email()}
				inputMode="email"
				autoCapitalize="off"
			/>
			<SecretLine line="identityCardNumber" label={m.item_value_id_card()} />
			<SecretLine line="passportNumber" label={m.item_value_passport()} />
			<SecretLine line="driversLicense" label={m.item_value_license()} />
			<SecretLine line="ssn" label={m.item_value_ssn()} />
		</>
	);
}

type PersonLine = Exclude<
	OptionalLine,
	| "tags"
	| "notes"
	| "codeSettings"
	| "totpSecret"
	| "totpIssuer"
	| "billingAddress"
>;

function OptionalText({
	line,
	label,
	...props
}: { line: PersonLine; label: string } & Parameters<typeof Input>[0]) {
	const text = useText(line);
	return (
		<OptionalLineOf line={line} label={label}>
			<Input
				{...text}
				{...props}
				className={cn(text.value === "" && "text-ink-quiet")}
			/>
		</OptionalLineOf>
	);
}

/** Written as the app says dates. A field of the browser would follow the language of the browser. */
function BirthdayLine() {
	const { m } = useI18n();
	const { value, onValueChange, ...text } = useText("dateOfBirth");
	return (
		<OptionalLineOf
			line="dateOfBirth"
			label={m.item_value_birthday()}
			error={useProblem("dateOfBirth")}
		>
			<GroupedInput
				{...text}
				value={value}
				onChange={onValueChange}
				format={(next) => asBirthday(next, value)}
				inputMode="numeric"
				placeholder={m.form_birthday_ask()}
			/>
		</OptionalLineOf>
	);
}

function SecretLine({ line, label }: { line: PersonLine; label: string }) {
	const text = useText(line);
	return (
		<OptionalLineOf line={line} label={label}>
			<SecretInput {...text} />
		</OptionalLineOf>
	);
}

/** One entry of a list with other parts, all others as they are. */
const withPart = <Entry extends { id: string }>(
	entries: Entry[],
	id: string,
	part: Partial<NoInfer<Entry>>,
): Entry[] =>
	entries.map((entry) => (entry.id === id ? { ...entry, ...part } : entry));

function AddressLine({
	address,
	isFirst,
}: {
	address: Address;
	isFirst: boolean;
}) {
	const { m } = useI18n();
	const { start, change, fresh } = useEntry();
	const before = start.addresses.find(({ id }) => id === address.id);
	const field = (
		<AddressInput
			value={address}
			// It stays while somebody empties it.
			hasState={Boolean(before?.state || address.state)}
			autoFocus={fresh === address.id}
			onChange={(part) =>
				change((now) => ({
					...now,
					addresses: withPart<Address>(now.addresses, address.id, part),
				}))
			}
			labels={{
				street: m.form_street(),
				zip: m.form_zip(),
				city: m.form_city(),
				state: m.form_state(),
				country: m.form_country(),
			}}
		/>
	);
	return isFirst ? (
		<FieldGroup hasLines label={m.item_step_postal_address()}>
			{field}
		</FieldGroup>
	) : (
		<EntryLine
			list="addresses"
			id={address.id}
			label={m.item_value_another_address()}
			isGroup
		>
			{field}
		</EntryLine>
	);
}

const PHONE_KINDS = ["Mobile", "Home", "Work", "Other"];

function PhoneLine({ phone }: { phone: PhoneNumber }) {
	const { m } = useI18n();
	const { change, fresh } = useEntry();
	const set = (part: Partial<PhoneNumber>) =>
		change(
			(now): Draft => ({
				...now,
				phones: withPart(now.phones, phone.id, part),
			}),
		);
	const kinds = PHONE_KINDS.includes(phone.label)
		? PHONE_KINDS
		: [phone.label, ...PHONE_KINDS];
	return (
		<EntryLine list="phones" id={phone.id} label={m.item_value_phone()}>
			<Input
				value={phone.number}
				onValueChange={(number) => set({ number })}
				autoFocus={fresh === phone.id}
				inputMode="tel"
			/>
			<Menu>
				<MenuTrigger
					render={
						<Button
							variant="quiet"
							aria-label={m.form_phone_kind({ kind: phoneLabel(phone.label) })}
							className="phone:h-11"
						/>
					}
				>
					{phoneLabel(phone.label)}
					<IconChevronDown className="size-3.5" />
				</MenuTrigger>
				<MenuContent>
					<MenuChoice
						value={phone.label}
						onChange={(label) => set({ label })}
						options={kinds.map((value) => ({
							value,
							label: phoneLabel(value),
						}))}
					/>
				</MenuContent>
			</Menu>
		</EntryLine>
	);
}
