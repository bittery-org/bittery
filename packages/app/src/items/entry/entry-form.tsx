import { ItemDraftRefused } from "@bittery/client-runtime/client";
import {
	creatableVaults,
	errorText,
	isCancelled,
} from "@bittery/client-runtime/presentation";
import { useRuntimeClient } from "@bittery/client-runtime/react";
import { useI18n } from "@bittery/i18n/react";
import {
	Button,
	cn,
	DialogFooter,
	Field,
	Input,
	NameField,
	Still,
} from "@bittery/ui";
import { type ReactNode, useEffect, useRef, useState } from "react";
import { useToast } from "../../frame/messages";
import { filesThatFit } from "../file-size";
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

const kindLines: Record<
	Draft["category"],
	(props: { isShort?: boolean }) => ReactNode
> = {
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
	aside,
	className,
	linesClassName,
}: {
	form: Form;
	/** What it throws is said here. The form stays, with everything in it. */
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
	/** At the other end of the buttons, for what is seldom wanted. */
	aside?: ReactNode;
	className?: string;
	/** For a form whose lines lie on a surface of their own. */
	linesClassName?: string;
}) {
	const { m } = useI18n();
	const toast = useToast();
	const file = useRef<HTMLInputElement>(null);
	const { draft, start, isNew, isSaving } = form;
	const { vaults } = useItems();
	/** An Item that is there may stay where it is. Every other Vault has to be there to take it. */
	const isThere = (vaultId: string) =>
		(!isNew && vaultId === start.vaultId) ||
		creatableVaults(vaults).some(({ id }) => id === vaultId);
	const KindLines = kindLines[draft.category];
	const isNothingYet =
		isNew && !draft.text.title.trim() && draft.text.cardNumber === "";

	const save = async () => {
		if (isNothingYet) return;
		try {
			await form.save(async () => {
				const finished = await form.finish();
				if (!finished) return;
				if (!isThere(finished.vaultId)) return form.refuse("vault");
				await onSave(finished);
			});
		} catch (error) {
			if (error instanceof ItemDraftRefused) form.refuse(error.field);
			else if (!isCancelled(error)) toast.error(errorText(error));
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
				<Still isStill={isSaving}>
					<div className={cn("contents", linesClassName)}>
						{isNew || isShort ? <NewName isShort={isShort} /> : <Name />}
						<KindLines isShort={isShort} />
						{isShort && <VaultLine />}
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
						{!isShort && (
							<>
								<VaultLine />
								<MoreLines onChooseFile={() => file.current?.click()} />
								<input
									ref={file}
									type="file"
									multiple
									hidden
									data-testid="file-input"
									onChange={({ target }) => {
										const added = filesThatFit(
											[...(target.files ?? [])],
											toast,
										).map(newEntry.file);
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
					</div>
				</Still>
				<DialogFooter className="mt-1 pr-[calc(var(--sheet-inset)+var(--form-aside,0px))] phone:mt-auto phone:pr-(--sheet-inset)">
					{aside && <div className="mr-auto">{aside}</div>}
					{/* On the phone the arrow at the top does the same. */}
					<Button
						variant={isShort ? "quiet" : "normal"}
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
function NewName({ isShort }: { isShort: boolean }) {
	const { m } = useI18n();
	const { draft, finishName } = useEntry();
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
			onBlur={() => void finishName()}
			label={useNameLabel()}
			placeholder={examples[draft.category]}
			picture={<EntryPicture draft={draft} isSmall={isShort} />}
			isLow={isShort}
			error={useProblem("title")}
			hint={useTwinHint()}
		/>
	);
}

/** Two Items with the same name in one Vault are hard to tell apart later. */
function useTwinHint(): string | undefined {
	const { m } = useI18n();
	const runtime = useRuntimeClient();
	const { accountId, draft, isNew } = useEntry();
	const { category, vaultId } = draft;
	const title = draft.text.title.trim();
	const [found, setFound] = useState({ title: "", twins: 0 });
	useEffect(() => {
		if (!isNew || title === "") return;
		let isAsked = true;
		runtime
			.countTwins({
				accountId,
				vaultId,
				category: category === "totp" ? "authenticator" : category,
				title,
			})
			.then(
				(twins) => isAsked && setFound({ title, twins }),
				() => {},
			);
		return () => {
			isAsked = false;
		};
	}, [runtime, accountId, vaultId, category, title, isNew]);
	const { twins } = found;
	if (twins === 0 || found.title !== title) return undefined;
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
