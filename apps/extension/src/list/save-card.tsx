import { useI18n } from "@bittery/i18n/react";
import { Button, Chooser } from "@bittery/ui";
import { IconCheck, IconChevronDown } from "@bittery/ui/icons";
import { type ReactNode, useEffect, useRef, useState } from "react";
import type {
	LoginToChange,
	SaveAnswer,
	SaveContent,
} from "@/runtime/save-messages";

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
	const above = useRef<HTMLDivElement>(null);
	// In large text what went wrong would stand further down than anybody sees.
	useEffect(() => {
		if (hasFailed) above.current?.scrollTo(0, above.current.scrollHeight);
	}, [hasFailed]);
	if (content.type === "saved") {
		const { vaultName, next } = content;
		return (
			<div
				role="status"
				className="flex min-h-10 flex-wrap items-center gap-x-2.5 px-2"
			>
				<IconCheck className="shrink-0 text-good" />
				<span className="min-w-0 flex-1 basis-24 py-1 [overflow-wrap:anywhere]">
					{m.save_done({ vault: vaultName })}
				</span>
				{next && (
					<Button
						variant="quiet"
						onClick={() => onAnswer({ type: next })}
						className="ml-auto"
					>
						{next === "undo" ? m.undo() : m.save_change()}
					</Button>
				)}
				{hasFailed && <Failed />}
			</div>
		);
	}
	const isNew = content.type === "save" && !content.isSaved;
	const { host } = content;
	return (
		// The page around it sees how high it is. So each question has the same height, whatever it is about.
		// biome-ignore lint/a11y/noStaticElementInteractions: the key belongs to the buttons inside
		<div
			data-testid="save-card"
			className="flex h-53 flex-col p-2"
			onKeyDown={({ key }) => {
				if (key === "Escape") onAnswer({ type: "notNow" });
			}}
		>
			{/* The buttons are always whole. In large text all of this scrolls, and else only what it is about. */}
			<div
				ref={above}
				className="-mx-1 flex min-h-0 flex-1 flex-col overflow-y-auto px-1"
			>
				<div className="-mx-1 min-h-6 flex-1 overflow-y-auto px-1">
					<h1 className="font-semibold text-value">
						{content.type === "change"
							? m.save_change_title()
							: content.type === "save" && content.isSaved
								? m.save_where()
								: m.save_title()}
					</h1>
					<p className="truncate text-ink-soft text-small">{host}</p>
					{content.type === "change" ? (
						<Changes content={content} chosen={login} onChoose={setLogin} />
					) : (
						<dl className="mt-2.5 rounded-in bg-well shadow-well">
							{content.userName && (
								<Fact name={m.item_step_username()}>
									<span className="block truncate">{content.userName}</span>
								</Fact>
							)}
							{content.type === "save" && (
								<Fact name={m.vault()}>
									<Places
										content={content}
										chosen={place}
										onChoose={setPlace}
										onNew={onNew}
									/>
								</Fact>
							)}
						</dl>
					)}
				</div>
				{content.type === "change" && (
					<OtherPeople count={content.logins[login ?? -1]?.otherPeople} />
				)}
				{hasFailed && <Failed />}
			</div>
			<Answers>
				{isNew && (
					<Button
						variant="quiet"
						onClick={() => onAnswer({ type: "never" })}
						className="-ml-2 mr-auto"
					>
						{m.save_never()}
					</Button>
				)}
				<Button
					variant="quiet"
					size="big"
					onClick={() => onAnswer({ type: "notNow" })}
				>
					{m.save_not_now()}
				</Button>
				{content.type === "saveLocked" ? (
					<Button variant="main" size="big" onClick={onUnlock}>
						{m.unlock_action()}
					</Button>
				) : content.type === "change" ? (
					<Button
						variant="main"
						size="big"
						disabled={login === null}
						onClick={() =>
							login !== null && onAnswer({ type: "change", login })
						}
					>
						{m.save_change()}
					</Button>
				) : (
					<Button
						variant="main"
						size="big"
						onClick={() => onAnswer({ type: "save", place })}
					>
						{m.save()}
					</Button>
				)}
			</Answers>
		</div>
	);
}

/** In large text each button may take a line of its own, and its words more than one. */
export const Answers = ({ children }: { children: ReactNode }) => (
	<div className="mt-3 flex flex-wrap items-center justify-end gap-1.5 *:h-auto *:min-h-9 *:max-w-full *:whitespace-normal">
		{children}
	</div>
);

export function Failed() {
	const { m } = useI18n();
	return (
		<p role="alert" className="mt-2 basis-full text-danger-ink text-small">
			{m.save_failed()}
		</p>
	);
}

const Fact = ({ name, children }: { name: string; children: ReactNode }) => (
	<div className="grid grid-cols-[6.5rem_minmax(0,1fr)] items-baseline px-3 py-2.5 not-first:border-t">
		<dt className="text-ink-soft text-small">{name}</dt>
		<dd>{children}</dd>
	</div>
);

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
	const options = places.map(({ name, people }, at) => ({
		value: String(at),
		label: name,
		note: people === 1 ? m.vault_only_you() : m.vault_people({ count: people }),
	}));
	const place = options[chosen];
	if (!place) return null;
	const name = (
		<span className="block min-w-0 flex-1 [overflow-wrap:anywhere]">
			{place.label}
			<span className="block text-ink-soft text-small">{place.note}</span>
		</span>
	);
	if (places.length === 1) return name;
	return (
		<Chooser
			title={m.vault()}
			ask={m.vault_find()}
			options={options}
			value={place.value}
			// The Vaults lie over all of the question. So one of them comes under the pointer, and then a button.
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
					className="-my-1 flex w-full items-center gap-2 rounded-in py-1 text-left"
				>
					{name}
					<IconChevronDown className="text-ink-quiet" />
				</button>
			}
		/>
	);
}

function Changes({
	content: { logins },
	chosen,
	onChoose,
}: {
	content: Extract<SaveContent, { type: "change" }>;
	chosen: number | null;
	onChoose: (login: number) => void;
}) {
	const { m } = useI18n();
	const [only] = logins;
	return (
		<div className="mt-2 text-small">
			{logins.length === 1 && only ? (
				<p className="text-pretty text-ink-soft [overflow-wrap:anywhere]">
					{m.save_change_text({ name: only.title, vault: only.vaultName })}
				</p>
			) : (
				<Logins
					legend={m.save_which()}
					logins={logins}
					chosen={chosen}
					onChoose={onChoose}
				/>
			)}
		</div>
	);
}

/** Who else gets what is saved. It changes with the login that is chosen. */
export function OtherPeople({ count = 0 }: { count?: number }) {
	const { m } = useI18n();
	return (
		<p role="status" className="text-small not-empty:mt-1.5">
			{count === 1
				? m.save_change_person()
				: count > 1 && m.save_change_people({ count })}
		</p>
	);
}

/** What it is called, whose it is, and in which Vault. */
export function Logins({
	legend,
	logins,
	chosen,
	onChoose,
}: {
	legend: string;
	logins: readonly LoginToChange[];
	chosen: number | null;
	onChoose: (login: number) => void;
}) {
	return (
		<fieldset className="rounded-in bg-well shadow-well">
			<legend className="mb-1.5 text-ink-soft">{legend}</legend>
			{logins.map((login, at) => (
				<label
					key={at}
					className="flex items-center gap-2.5 px-3 py-2 not-first:border-t"
				>
					<input
						type="radio"
						name="login"
						checked={chosen === at}
						onChange={() => onChoose(at)}
					/>
					<span className="min-w-0">
						<span className="block truncate font-medium">{login.title}</span>
						<span className="block truncate text-ink-soft">
							{[login.userName, login.vaultName, login.account]
								.filter(Boolean)
								.join(" · ")}
						</span>
					</span>
				</label>
			))}
		</fieldset>
	);
}
