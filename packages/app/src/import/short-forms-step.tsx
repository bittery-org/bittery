import { useI18n } from "@bittery/i18n/react";
import { Button, cn, GroupedInput, Lines, Switch } from "@bittery/ui";
import { IconArrowRight, IconChevronLeft } from "@bittery/ui/icons";
import { useRef, useState } from "react";
import { flushSync } from "react-dom";
import { SettingEnd, SettingText, settingStack } from "../settings/setting-row";
import { asShortForm, isShortFormFine } from "../vaults/short-form-text";
import type { FoundShortForm } from "./short-forms";
import type { Suggestion } from "./use-import";

const isFine = ({ shortForm }: Suggestion) =>
	shortForm !== "" && isShortFormFine(shortForm);

/** One answer for all Vaults, and whoever wants to looks at each of them. */
export function ShortForms({
	suggestions,
	onChange,
	onStart,
	onBack,
}: {
	suggestions: readonly Suggestion[];
	onChange: (
		sourceId: string,
		next: Partial<Pick<Suggestion, "shortForm" | "isOn">>,
	) => void;
	/** With the short forms at the Vaults, or with everything as it is in the file. */
	onStart: (tidies: boolean) => void;
	onBack: () => void;
}) {
	const { m } = useI18n();
	const [first, second] = suggestions;
	const [isEach, setIsEach] = useState(suggestions.length === 1);
	const [isChecked, setIsChecked] = useState(false);
	const list = useRef<HTMLUListElement>(null);
	const chosen = suggestions.filter(({ isOn }) => isOn);
	if (!first?.vault.shortForm) return null;
	const { titles, shortForm } = first.vault.shortForm;
	const focusInList = (selector: string) =>
		list.current?.querySelector<HTMLInputElement>(selector)?.focus();
	const start = () => {
		if (chosen.every(isFine)) return onStart(true);
		flushSync(() => setIsChecked(true));
		focusInList("input[aria-invalid=true]");
	};
	const showEach = () => {
		flushSync(() => setIsEach(true));
		focusInList("input");
	};
	return (
		<div className={settingStack} data-testid="import-short-forms">
			<SettingText>
				<b>
					{suggestions.length === 1
						? m.import_short_form_in({ vault: first.vault.name })
						: m.import_short_forms_in({ count: suggestions.length })}
				</b>{" "}
				{m.import_short_forms_ask({
					example: `${shortForm} ${firstWord(titles[0])}`.toLowerCase(),
				})}
			</SettingText>
			<ul className="-mx-inset mt-1 mb-2 grid gap-1.5 rounded-in bg-well px-inset py-3.5 shadow-well phone:mx-0 phone:gap-0 phone:divide-y phone:px-4 phone:py-1">
				<BeforeAndAfter form={first.vault.shortForm} title={titles[0]} />
				<BeforeAndAfter
					form={(second ?? first).vault.shortForm}
					title={second ? second.vault.shortForm?.titles.at(-1) : titles.at(-1)}
				/>
			</ul>
			{isEach ? (
				<Lines
					ref={list}
					className="max-h-76 overflow-y-auto overscroll-contain [scrollbar-color:var(--color-line-strong)_transparent] [scrollbar-width:thin] phone:max-h-none"
				>
					{suggestions.map((suggestion) => (
						<Each
							key={suggestion.vault.id}
							suggestion={suggestion}
							isWrong={isChecked && suggestion.isOn && !isFine(suggestion)}
							onChange={(next) => onChange(suggestion.vault.id, next)}
						/>
					))}
				</Lines>
			) : (
				<Button
					variant="quietLink"
					className="justify-self-start"
					onClick={showEach}
				>
					{m.import_short_forms_all({ count: suggestions.length })}
				</Button>
			)}
			<SettingEnd className="phone:flex-col-reverse phone:*:w-full phone:*:flex-none">
				<Button
					variant="quiet"
					onClick={onBack}
					className="-ml-3 mr-auto phone:hidden"
				>
					<IconChevronLeft />
					{m.ui_back()}
				</Button>
				<Button onClick={() => onStart(false)}>{m.import_unchanged()}</Button>
				<Button
					variant="main"
					data-first-focus
					data-testid="import-tidy-button"
					disabled={chosen.length === 0}
					onClick={start}
				>
					{chosen.length === suggestions.length
						? m.import_tidy()
						: m.import_tidy_some({ count: chosen.length })}
				</Button>
			</SettingEnd>
		</div>
	);
}

const firstWord = (title = "") => /[\p{L}\p{N}]+/u.exec(title)?.[0] ?? "";

function BeforeAndAfter({
	form,
	title,
}: {
	form: FoundShortForm | null;
	title?: string;
}) {
	if (!form || !title) return null;
	return (
		<li className="grid min-h-7 grid-cols-[minmax(0,1fr)_1.25rem_minmax(0,1fr)] items-center gap-3 phone:grid-cols-1 phone:gap-0 phone:py-2.5">
			<span className="truncate text-ink-quiet">
				<b className="font-semibold text-symbol">{form.beginning}</b>{" "}
				{form.separator} {title}
			</span>
			<IconArrowRight className="size-3.5 text-ink-quiet phone:hidden" />
			<span className="truncate font-medium">{title}</span>
		</li>
	);
}

function Each({
	suggestion: { vault, shortForm, isOn },
	isWrong,
	onChange,
}: {
	suggestion: Suggestion;
	isWrong: boolean;
	onChange: (next: Partial<Pick<Suggestion, "shortForm" | "isOn">>) => void;
}) {
	const { m } = useI18n();
	const form = vault.shortForm;
	if (!form) return null;
	const [title] = form.titles;
	return (
		<li
			data-testid="import-short-form"
			className="flex min-h-13 items-center gap-3 border-t first:border-t-0"
		>
			<div className="min-w-0 flex-1">
				<p className="truncate leading-5">{vault.name}</p>
				<p
					className={cn(
						"truncate text-ink-quiet text-small leading-4.5",
						isWrong && "text-danger-ink",
					)}
					role={isWrong ? "alert" : undefined}
				>
					{isWrong
						? m.short_form_wrong()
						: isOn
							? title
							: `${form.beginning} ${form.separator} ${title}`}
				</p>
			</div>
			<GroupedInput
				value={shortForm}
				onChange={(next) => onChange({ shortForm: next })}
				format={asShortForm}
				disabled={!isOn}
				aria-label={m.import_short_form_for({ vault: vault.name })}
				aria-invalid={isWrong || undefined}
				autoCapitalize="characters"
				autoCorrect="off"
				spellCheck={false}
				className="w-18 shrink-0 text-center tracking-caps"
			/>
			<Switch
				checked={isOn}
				onCheckedChange={(next) => onChange({ isOn: next })}
				aria-label={m.import_short_form_take({ vault: vault.name })}
			/>
		</li>
	);
}
