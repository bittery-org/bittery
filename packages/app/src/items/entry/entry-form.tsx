import { useI18n } from "@bittery/i18n/react";
import { Button, cn, DialogFooter, Field, Input, NameField } from "@bittery/ui";
import { type ReactNode, useRef, useState } from "react";
import { useItems } from "../items-provider";
import { CardLines, LongLine, NoteLine } from "./card-lines";
import { AuthenticatorLines } from "./code-lines";
import { type Draft, newEntry } from "./draft";
import { EntryPicture } from "./entry-picture";
import { FileLines } from "./file-lines";
import { IdentityLines } from "./identity-lines";
import { useProblem, useText } from "./lines";
import { LoginLines } from "./login-lines";
import { MoreLines } from "./more-lines";
import { OwnFields } from "./own-fields";
import { TagsLine } from "./tags-line";
import {
	EntryProvider,
	type EntryForm as Form,
	useEntry,
} from "./use-entry-form";
import { VaultLine } from "./vault-line";

const kindLines: Record<Draft["category"], () => ReactNode> = {
	login: LoginLines,
	"credit-card": CardLines,
	"secure-note": NoteLine,
	identity: IdentityLines,
	totp: AuthenticatorLines,
};

/** One form for a new Item in its dialog and for one that is there, in its card. */
export function EntryForm({
	form,
	onSave,
	onCancel,
	testId,
	isShort = false,
	saveWord,
	children,
	className,
}: {
	form: Form;
	/** What it throws is said by whoever saves. The form stays, with everything in it. */
	onSave: (draft: Draft) => Promise<void>;
	onCancel: () => void;
	testId: string;
	/**
	 * Only what a website asks for, the note and the Vault. Whatever else the Item has stays as it is.
	 */
	isShort?: boolean;
	/** For a form that does more than to save. */
	saveWord?: string;
	/** Stands below the lines. */
	children?: ReactNode;
	className?: string;
}) {
	const { m } = useI18n();
	const [isSaving, setIsSaving] = useState(false);
	const file = useRef<HTMLInputElement>(null);
	const { draft, isNew } = form;
	const KindLines = kindLines[draft.category];
	const isNothingYet =
		isNew && !draft.text.title.trim() && draft.text.cardNumber === "";

	const save = async () => {
		if (isSaving || isNothingYet) return;
		const finished = form.finish();
		if (!finished) return;
		setIsSaving(true);
		try {
			await onSave(finished);
		} finally {
			setIsSaving(false);
		}
	};

	return (
		<EntryProvider value={form}>
			<form
				noValidate
				data-testid={testId}
				onSubmit={(event) => {
					event.preventDefault();
					void save();
				}}
				className={cn(
					"grid gap-2 phone:flex phone:flex-1 phone:flex-col phone:gap-2.5",
					className,
				)}
			>
				{isNew || isShort ? <NewName /> : <Name />}
				<KindLines />
				{draft.category !== "secure-note" && (
					<LongLine
						line="notes"
						label={m.item_value_note()}
						isAlwaysThere={isShort}
					/>
				)}
				{!isShort && (
					<>
						<OwnFields />
						<FileLines />
						<TagsLine />
					</>
				)}
				<VaultLine />
				{!isShort && (
					<>
						<MoreLines onChooseFile={() => file.current?.click()} />
						<input
							ref={file}
							type="file"
							multiple
							hidden
							data-testid="file-input"
							onChange={({ target }) => {
								const added = [...(target.files ?? [])].map(newEntry.file);
								target.value = "";
								form.change((now) => ({
									...now,
									files: [...now.files, ...added],
								}));
							}}
						/>
					</>
				)}
				{children}
				<DialogFooter className="mt-1 pr-[calc(var(--sheet-inset)+var(--form-aside,0px))] phone:mt-auto phone:pr-(--sheet-inset)">
					{/* On the phone the arrow at the top does the same. */}
					<Button
						onClick={onCancel}
						disabled={isSaving}
						className="phone:hidden"
						data-testid="item-form-cancel-button"
					>
						{m.cancel()}
					</Button>
					<Button
						type="submit"
						variant="main"
						disabled={isNothingYet}
						busy={isSaving && m.form_saving()}
						data-testid="item-form-submit-button"
					>
						{saveWord ?? m.save()}
					</Button>
				</DialogFooter>
			</form>
		</EntryProvider>
	);
}

/** An identity has a name of its own, and that is the one of a person. */
function useNameLabel() {
	const { m } = useI18n();
	return useEntry().draft.category === "identity"
		? m.item_value_entry_name()
		: m.item_value_name();
}

function Name() {
	const label = useNameLabel();
	return (
		<Field label={label} error={useProblem("title")}>
			<Input {...useText("title")} data-first-focus="" />
		</Field>
	);
}

/** The first line of a new Item, and of a short form. Its picture appears while somebody writes. */
function NewName() {
	const { m } = useI18n();
	const { draft, finishName, isNew } = useEntry();
	const text = useText("title");
	const examples: Record<Draft["category"], string> = {
		login: m.form_name_ask_login(),
		"credit-card": m.form_name_ask_card(),
		"secure-note": m.form_name_ask_note(),
		identity: m.form_name_ask_identity(),
		totp: m.form_name_ask_authenticator(),
	};
	return (
		<NameField
			{...text}
			key={draft.category}
			autoFocus
			onBlur={finishName}
			label={useNameLabel()}
			placeholder={examples[draft.category]}
			picture={<EntryPicture draft={draft} />}
			error={useProblem("title")}
			hint={useTwinHint(draft, isNew)}
		/>
	);
}

/** Two Items with the same name in one Vault are hard to tell apart later. */
function useTwinHint(
	{ category, vaultId, text }: Draft,
	isNew: boolean,
): string | undefined {
	const { m } = useI18n();
	const { items } = useItems();
	const title = text.title.trim();
	if (!isNew || title.length < 2) return undefined;
	const twins = items.filter(
		(item) =>
			item.vaultId === vaultId &&
			item.category === category &&
			item.title.trim().toLowerCase() === title.toLowerCase(),
	).length;
	if (twins === 0) return undefined;
	const better: Record<Draft["category"], string> = {
		login: m.form_twin_login({ title }),
		totp: m.form_twin_login({ title }),
		"credit-card": m.form_twin_card({ title }),
		"secure-note": m.form_twin_note({ title }),
		identity: m.form_twin_identity({ title }),
	};
	return twins === 1
		? m.form_twin({ better: better[category] })
		: m.form_twins({ count: twins, better: better[category] });
}
