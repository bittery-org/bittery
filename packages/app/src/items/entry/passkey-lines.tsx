import { useI18n } from "@bittery/i18n/react";
import { EntryLine } from "./lines";
import { useEntry } from "./use-entry-form";

/** A website may know one no longer. Then it can go without the rest of the login. */
export function PasskeyLines() {
	const { m } = useI18n();
	return useEntry().draft.passkeys.map(({ id, rpId, rpName, userName }) => (
		<EntryLine
			key={id}
			list="passkeys"
			id={id}
			label={m.item_value_passkey()}
			name={`${m.item_value_passkey()} ${rpName || rpId}`}
		>
			<span
				data-testid="passkey-line"
				className="flex min-h-9 min-w-0 flex-1 items-center pl-inset phone:min-h-11 phone:pl-0"
			>
				<span className="truncate">
					{rpName || rpId}
					<small className="ml-2 text-ink-quiet text-small">{userName}</small>
				</span>
			</span>
		</EntryLine>
	));
}
