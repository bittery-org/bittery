import { errorText } from "@bittery/client-runtime/presentation";
import { useRuntimeKeyWords } from "@bittery/client-runtime/react";
import { useState } from "react";
import { useI18n } from "@/providers/i18n-provider";

/** The words of one key in both languages, or without a User those of the own key. */
function Words({ userId = null }: { userId?: string | null }) {
	const read = useRuntimeKeyWords(userId);
	const { m } = useI18n();
	if (read.status === "ready")
		return (
			<div className="space-y-1 font-mono text-xs" data-testid="key-words">
				<p lang="de">{read.data.de.join(" ")}</p>
				<p lang="en" className="text-muted-foreground">
					{read.data.en.join(" ")}
				</p>
			</div>
		);
	if (read.status === "failed")
		return (
			<p role="alert" className="text-destructive text-xs">
				{errorText(read.error)}
			</p>
		);
	return read.status === "offline" ? (
		<p className="text-muted-foreground text-xs">
			{m.server_read_offline_title()}
		</p>
	) : null;
}

/** The own eight words. Whoever shares a Vault with this person can look at the same ones. */
export function OwnKeyWords() {
	const { m } = useI18n();
	return (
		<section className="space-y-3 rounded-lg border bg-card p-4">
			<h3 className="font-medium text-sm">{m.settings_key_words_title()}</h3>
			<p className="text-muted-foreground text-sm">
				{m.settings_key_words_description()}
			</p>
			<Words />
		</section>
	);
}

/** The words of somebody else, where a Vault is given to them. They are asked for when it is open. */
export function PersonKeyWords({
	userId,
	startsOpen = false,
}: {
	userId: string;
	startsOpen?: boolean;
}) {
	const [isOpen, setIsOpen] = useState(startsOpen);
	const { m } = useI18n();
	return (
		<details
			open={isOpen}
			onToggle={(event) => setIsOpen(event.currentTarget.open)}
			className="mt-1 text-muted-foreground text-xs"
		>
			<summary className="cursor-pointer">{m.key_words_of_person()}</summary>
			{isOpen && (
				<div className="mt-1 space-y-1">
					<Words userId={userId} />
					<p>{m.key_words_of_person_hint()}</p>
				</div>
			)}
		</details>
	);
}
