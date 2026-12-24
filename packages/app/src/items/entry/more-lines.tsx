import { useI18n } from "@bittery/i18n/react";
import {
	Button,
	cn,
	Menu,
	MenuContent,
	MenuItem,
	MenuTrigger,
} from "@bittery/ui";
import {
	IconFileText,
	IconGlobe,
	IconHouse,
	IconIdCard,
	IconLock,
	IconMail,
	IconPaperclip,
	IconPencil,
	IconPhone,
	IconPlus,
	IconSettings,
	IconSmartphone,
	IconTag,
	IconUserRound,
} from "@bittery/ui/icons";
import { type ReactNode, useEffect, useRef } from "react";
import {
	type Draft,
	type ListName,
	newEntry,
	type OptionalLine,
} from "./draft";
import { useEntry } from "./use-entry-form";

/** Everything that is not in the form yet and could be. */
export function MoreLines({
	onChooseFile,
}: {
	/** Nothing while the Server does not have the Item yet, because it takes no file for it then. */
	onChooseFile: () => void;
}) {
	const { m } = useI18n();
	const { draft, change, fresh, isNew } = useEntry();
	const button = useRef<HTMLButtonElement>(null);
	useEffect(() => {
		// An empty line has gone, and the focus with it.
		if (fresh === "more" && document.activeElement === document.body)
			button.current?.focus();
	}, [fresh]);

	const line = (name: OptionalLine, label: string, sign: ReactNode) =>
		!draft.lines.includes(name) && (
			<MenuItem
				key={name}
				onClick={() =>
					change((now) => ({ ...now, lines: [...now.lines, name] }), name)
				}
			>
				{sign}
				{label}
			</MenuItem>
		);
	const entry = <Name extends ListName>(
		list: Name,
		make: () => Draft[Name][number],
		label: string,
		sign: ReactNode,
	) => (
		<MenuItem
			key={label}
			onClick={() => {
				const made = make();
				change((now) => ({ ...now, [list]: [...now[list], made] }), made.id);
			}}
		>
			{sign}
			{label}
		</MenuItem>
	);

	const hasCode = draft.text.totpSecret !== "" || draft.category === "totp";
	const ofKind: Record<Draft["category"], ReactNode> = {
		login: (
			<>
				{line("totpSecret", m.item_step_code(), <IconSmartphone />)}
				{entry(
					"websites",
					newEntry.websites,
					m.form_another_website(),
					<IconGlobe />,
				)}
			</>
		),
		"credit-card": line(
			"billingAddress",
			m.item_value_billing_address(),
			<IconHouse />,
		),
		identity: (
			<>
				{line("middleName", m.form_middle_name(), <IconUserRound />)}
				{line("dateOfBirth", m.item_value_birthday(), <IconIdCard />)}
				{line("email", m.item_value_email(), <IconMail />)}
				{entry("phones", newEntry.phones, m.item_value_phone(), <IconPhone />)}
				{entry(
					"addresses",
					newEntry.addresses,
					m.item_value_another_address(),
					<IconHouse />,
				)}
				{line("identityCardNumber", m.item_value_id_card(), <IconIdCard />)}
				{line("passportNumber", m.item_value_passport(), <IconIdCard />)}
				{line("driversLicense", m.item_value_license(), <IconIdCard />)}
				{line("ssn", m.item_value_ssn(), <IconIdCard />)}
			</>
		),
		totp: line("totpIssuer", m.item_value_issuer(), <IconGlobe />),
		"secure-note": null,
	};

	return (
		<div
			className={cn(
				"flex min-h-9 items-center pl-[calc(var(--form-label)-var(--spacing-inset))] phone:pl-0",
				isNew && "pl-[calc(var(--form-label)-0.375rem)]",
			)}
		>
			<Menu>
				<MenuTrigger
					render={
						<Button
							ref={button}
							variant="quiet"
							data-testid="form-more"
							className="px-2 font-quiet phone:h-11 [&_svg]:size-3.5"
						>
							<IconPlus />
							{m.form_more()}
						</Button>
					}
				/>
				<MenuContent>
					{ofKind[draft.category]}
					{draft.category !== "secure-note" &&
						line("notes", m.item_value_note(), <IconFileText />)}
					{line("tags", m.tags(), <IconTag />)}
					<MenuItem onClick={onChooseFile}>
						<IconPaperclip />
						{m.item_value_file()}
					</MenuItem>
					{entry("fields", newEntry.text, m.form_own_field(), <IconPencil />)}
					{entry(
						"fields",
						newEntry.secret,
						m.form_secret_field(),
						<IconLock />,
					)}
					{hasCode &&
						line("codeSettings", m.form_code_kind(), <IconSettings />)}
				</MenuContent>
			</Menu>
		</div>
	);
}
