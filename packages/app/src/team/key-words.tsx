import { errorText } from "@bittery/client-runtime/presentation";
import { useRuntimeKeyWords } from "@bittery/client-runtime/react";
import { useI18n } from "@bittery/i18n/react";
import { Button, cn } from "@bittery/ui";
import { useState } from "react";

/**
 * Eight words that stand for one key, or without a User for the own one. Whoever wants to be sure
 * compares them with the other person. Bittery only shows them.
 */
export function KeyWords({
	userId = null,
	look = "big",
	className,
}: {
	userId?: string | null;
	/** Where they stand below something else they are small. */
	look?: "big" | "small";
	className?: string;
}) {
	const { m, locale } = useI18n();
	const read = useRuntimeKeyWords(userId);
	// The other person may use Bittery in the other language, and both have to see the same words.
	const [language, setLanguage] = useState(locale);
	const other = language === "de" ? "en" : "de";
	if (read.status === "failed" || read.status === "offline")
		return (
			<p
				role="alert"
				className={cn("text-pretty text-danger-ink text-small", className)}
			>
				{read.status === "offline"
					? m.key_words_offline()
					: errorText(read.error)}
			</p>
		);
	const words = read.status === "ready" ? read.data[language] : NO_WORDS;
	return (
		<div className={cn("grid justify-items-start gap-1", className)}>
			<ol
				lang={language}
				data-testid="key-words"
				aria-busy={read.status !== "ready"}
				className={cn(
					"grid w-full grid-flow-col grid-cols-2 grid-rows-4 rounded-in bg-well shadow-well phone:max-w-none",
					look === "big"
						? "max-w-sm gap-x-8 gap-y-2.5 px-5 py-4.5 font-strong text-lead tracking-lead phone:gap-x-4 phone:gap-y-3 phone:px-4"
						: "max-w-xs gap-x-6 gap-y-1.5 px-inset py-3 font-medium text-small",
				)}
			>
				{words.map((word, index) => (
					<li
						// biome-ignore lint/suspicious/noArrayIndexKey: a word can come twice, and its place is what counts
						key={index}
						className="flex items-baseline gap-3"
					>
						<span
							aria-hidden
							className="w-3 font-quiet text-ink-quiet text-tiny tracking-normal"
						>
							{index + 1}
						</span>
						<span className="min-h-[1lh]">{word}</span>
					</li>
				))}
			</ol>
			<Button
				variant="quiet"
				onClick={() => setLanguage(other)}
				className="-ml-3 font-quiet"
			>
				{other === "en" ? m.key_words_in_english() : m.key_words_in_german()}
			</Button>
		</div>
	);
}

const NO_WORDS: readonly string[] = Array<string>(8).fill("");

/** The words of somebody else, small, with what to do if they are not the ones that this person sees. */
export function PersonWords({
	userId,
	name,
}: {
	userId: string;
	name: string;
}) {
	const { m } = useI18n();
	return (
		<div className="grid gap-2 pt-1 pb-1.5">
			<KeyWords userId={userId} look="small" />
			<p className="max-w-md text-pretty text-ink-quiet text-small">
				{m.key_words_differ({ name })}
			</p>
		</div>
	);
}
