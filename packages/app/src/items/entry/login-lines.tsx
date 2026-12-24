import { useI18n } from "@bittery/i18n/react";
import { Field, Input } from "@bittery/ui";
import { type KeyboardEvent, useMemo, useRef } from "react";
import { useItems } from "../items-provider";
import { CodeKeyLine, CodeSettingsLine } from "./code-lines";
import { EntryLine, useText } from "./lines";
import { frequentAddresses } from "./naming";
import { Links, PasswordLine, QuietLink } from "./password-line";
import { useEntry } from "./use-entry-form";

/** What a website asks for, in its order. */
export function LoginLines() {
	return (
		<>
			<Websites />
			<UsernameLine />
			<PasswordLine />
			<CodeKeyLine isOptional />
			<CodeSettingsLine />
		</>
	);
}

function Websites() {
	const { m } = useI18n();
	const { draft, change, fresh } = useEntry();
	const url = useText("url");
	const address = { inputMode: "url", autoCapitalize: "off" } as const;
	return (
		<>
			<Field label={m.item_value_website()}>
				<Input {...url} {...address} placeholder="netflix.com" />
			</Field>
			{draft.websites.map((website) => (
				<EntryLine
					key={website.id}
					list="websites"
					id={website.id}
					label={m.form_another_website()}
				>
					<Input
						{...address}
						value={website.url}
						autoFocus={fresh === website.id}
						onValueChange={(next) =>
							change((now) => ({
								...now,
								websites: now.websites.map((each) =>
									each.id === website.id ? { ...each, url: next } : each,
								),
							}))
						}
					/>
				</EntryLine>
			))}
		</>
	);
}

/** Below a new one stand the addresses that somebody uses most, one click away. */
function UsernameLine() {
	const { m } = useI18n();
	const { isNew, draft } = useEntry();
	const { items } = useItems();
	const text = useText("username");
	const often = useMemo(
		() => (isNew ? frequentAddresses(items, draft.vaultId) : []),
		[isNew, items, draft.vaultId],
	);
	const links = useRef<HTMLDivElement>(null);
	const onKeyDown = (event: KeyboardEvent) => {
		const first = links.current?.querySelector("button");
		if (event.key !== "ArrowDown" || !first) return;
		event.preventDefault();
		first.focus();
	};
	return (
		<Field
			label={m.item_step_username()}
			hint={
				often.length > 0 && (
					<div ref={links}>
						<Links>
							{often.map((address) => (
								<QuietLink
									key={address}
									// Tab leads from field to field. Arrow down leads here.
									tabIndex={-1}
									aria-pressed={text.value === address}
									onClick={() => {
										text.onValueChange(address);
										document.getElementById("password")?.focus();
									}}
								>
									{address}
								</QuietLink>
							))}
						</Links>
					</div>
				)
			}
		>
			<Input
				{...text}
				autoCapitalize="off"
				placeholder={isNew ? m.form_or_email() : undefined}
				onKeyDown={onKeyDown}
			/>
		</Field>
	);
}
