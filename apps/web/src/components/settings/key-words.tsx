import { errorText } from "@bittery/client-runtime/presentation";
import { useRuntimeKeyWords } from "@bittery/client-runtime/react";
import { useI18n } from "@/providers/i18n-provider";

/** The own eight words. Whoever shares a Vault with this person can look at the same ones. */
export function KeyWords() {
	const read = useRuntimeKeyWords();
	const { m } = useI18n();
	return (
		<section className="space-y-3 rounded-lg border bg-card p-4">
			<h3 className="font-medium text-sm">{m.settings_key_words_title()}</h3>
			<p className="text-muted-foreground text-sm">
				{m.settings_key_words_description()}
			</p>
			{read.status === "ready" && (
				<div
					className="space-y-1 font-mono text-sm"
					data-testid="own-key-words"
				>
					<p lang="de">{read.data.de.join(" ")}</p>
					<p lang="en" className="text-muted-foreground">
						{read.data.en.join(" ")}
					</p>
				</div>
			)}
			{read.status === "failed" && (
				<p role="alert" className="text-destructive text-sm">
					{errorText(read.error)}
				</p>
			)}
		</section>
	);
}
