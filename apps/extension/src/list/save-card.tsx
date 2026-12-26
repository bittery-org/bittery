import { useI18n } from "@bittery/i18n/react";
import { Chooser, cn } from "@bittery/ui";
import { IconCheck, IconChevronDown } from "@bittery/ui/icons";
import { useRef, useState } from "react";
import { FaceSign } from "@/look/vault";
import type { SaveAnswer, SaveContent } from "@/runtime/save-messages";
import { About, Logins, Question, Said, useOthers } from "./question";

/** Asks once, and says who will see it. The password itself is never here. */
export function SaveCard({
	content,
	hasFailed,
	onAnswer,
	onUnlock,
	onNew,
}: {
	content: SaveContent;
	hasFailed: boolean;
	onAnswer: (answer: SaveAnswer) => void;
	onUnlock: () => void;
	/** There is something else to see now. */
	onNew: () => void;
}) {
	const { m } = useI18n();
	const [place, setPlace] = useState(
		content.type === "save" ? content.suggested : 0,
	);
	const [login, setLogin] = useState<number | null>(
		content.type === "change" && content.logins.length === 1 ? 0 : null,
	);
	const others = useOthers(
		content.type === "change" ? content.logins[login ?? -1] : undefined,
	);
	const question = {
		testId: "save-card",
		hasFailed,
		onNotNow: () => onAnswer({ type: "notNow" }),
	};
	switch (content.type) {
		case "saved": {
			const { vaultName, next } = content;
			return (
				<Said
					sign={<IconCheck className="text-good" />}
					action={
						next
							? {
									word: next === "undo" ? m.undo() : m.save_change(),
									onClick: () => onAnswer({ type: next }),
								}
							: undefined
					}
				>
					{m.save_done({ vault: vaultName })}
					{hasFailed && (
						<span
							role="alert"
							className="block font-normal text-danger-ink text-small"
						>
							{m.save_failed()}
						</span>
					)}
				</Said>
			);
		}
		case "saveLocked":
			return (
				<Question
					{...question}
					title={m.save_title()}
					action={{ word: m.unlock_action(), onClick: onUnlock }}
				>
					<About {...content} />
				</Question>
			);
		case "save":
			return (
				<Question
					{...question}
					title={content.isSaved ? m.save_where() : m.save_title()}
					action={{
						word: m.save(),
						onClick: () => onAnswer({ type: "save", place }),
					}}
					never={
						content.isSaved
							? undefined
							: {
									word: m.save_never(),
									onClick: () => onAnswer({ type: "never" }),
								}
					}
				>
					<About {...content} />
					<Places
						content={content}
						chosen={place}
						onChoose={setPlace}
						onNew={onNew}
					/>
				</Question>
			);
		case "change": {
			const { logins, host } = content;
			const [only] = logins;
			return (
				<Question
					{...question}
					title={m.save_change_title()}
					{...(logins.length === 1
						? { words: `${m.save_change_history()} ${others}` }
						: { host, line: others || m.save_which() })}
					action={{
						word: m.save_change(),
						onClick:
							login === null
								? undefined
								: () => onAnswer({ type: "change", login }),
					}}
				>
					{logins.length === 1 && only ? (
						<About host={host} userName={only.userName} login={only} />
					) : (
						<Logins
							legend={m.save_which()}
							logins={logins}
							chosen={login}
							onChoose={setLogin}
						/>
					)}
				</Question>
			);
		}
	}
}

/** The one that is suggested, and all others once somebody wants another one. */
function Places({
	content: { places },
	chosen,
	onChoose,
	onNew,
}: {
	content: Extract<SaveContent, { type: "save" }>;
	chosen: number;
	onChoose: (place: number) => void;
	onNew: () => void;
}) {
	const { m } = useI18n();
	const button = useRef<HTMLButtonElement>(null);
	const [isOpen, setIsOpen] = useState(false);
	const options = places.map(({ name, vault, people }, at) => ({
		value: String(at),
		label: name,
		sign: <FaceSign vault={vault} className="size-3.75" />,
		note: people === 1 ? m.vault_only_you() : m.vault_people({ count: people }),
	}));
	const place = options[chosen];
	if (!place) return null;
	const words = (
		<>
			{place.sign}
			<span className="min-w-0 flex-1 py-1 font-medium text-value leading-5 [overflow-wrap:anywhere]">
				{place.label}
			</span>
			<span className="shrink-0 text-ink-soft text-small">{place.note}</span>
		</>
	);
	const look =
		"flex min-h-12 w-full items-center gap-2.25 border-y text-left outline-none";
	return (
		<div className="px-(--row-edge) pt-2.5">
			{places.length === 1 ? (
				<p className={look}>{words}</p>
			) : (
				<Chooser
					title={m.save_where()}
					ask={m.vault_find()}
					options={options}
					value={place.value}
					// The Vaults lie over all of the question. So one of them comes under the pointer, and then a button.
					isOver
					opened={{
						isOpen,
						at: button,
						onChange: (isOpen) => {
							setIsOpen(isOpen);
							onNew();
						},
					}}
					onChoose={(value) => onChoose(Number(value))}
					trigger={
						<button
							ref={button}
							type="button"
							className={cn(look, "rounded-in focus-visible:shadow-ring")}
						>
							{words}
							<IconChevronDown className="text-ink-soft" />
						</button>
					}
				/>
			)}
		</div>
	);
}
