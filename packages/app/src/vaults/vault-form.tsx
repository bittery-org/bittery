import { useRuntimeClient } from "@bittery/client-runtime/react";
import { useI18n } from "@bittery/i18n/react";
import {
	Button,
	ColorChoice,
	DialogFooter,
	FieldGroup,
	NameField,
	PICTURE_ACCEPT,
	SignChoice,
	type SignColor,
	Still,
} from "@bittery/ui";
import { IconImage, IconPencil } from "@bittery/ui/icons";
import { type ReactNode, useEffect, useRef, useState } from "react";
import { isPictureFine, type Picture, usePictureUrl } from "./picture";
import { ShortFormLine } from "./short-form";
import { isShortFormFine } from "./short-form-text";
import { vaultIcons } from "./vault-icons";
import { VaultSign } from "./vault-look";

export interface VaultDraft {
	name: string;
	color: SignColor;
	icon: string;
	/** Empty if it has none. */
	shortForm: string;
	picture: Picture;
}

/** What a Vault is called and how it looks, for a new one and for one that is there. */
export function VaultForm({
	start: now,
	vaultId,
	saveLabel,
	testId,
	onSave,
	onCancel,
	children,
}: {
	start: VaultDraft;
	/** The Vault that is changed, or nothing for a new one. */
	vaultId?: string;
	saveLabel: string;
	testId: string;
	/**
	 * With the Vault as it was when the form opened, because others may change it meanwhile. What this throws
	 * is said by whoever saves. The form stays.
	 */
	onSave: (draft: VaultDraft, start: VaultDraft) => Promise<void>;
	onCancel: () => void;
	children?: ReactNode;
}) {
	const { m } = useI18n();
	const runtime = useRuntimeClient();
	const isNew = vaultId === undefined;
	const [start] = useState(now);
	const [draft, setDraft] = useState(start);
	const [isIconOwn, setIsIconOwn] = useState(!isNew);
	const [isLookOpen, setIsLookOpen] = useState(!isNew);
	const [isShortFormWrong, setIsShortFormWrong] = useState(false);
	const [isSaving, setIsSaving] = useState(false);
	const isNameless = draft.name.trim() === "";
	const change = (part: Partial<VaultDraft>) =>
		setDraft((now) => ({ ...now, ...part }));
	const pictureUrl = usePictureUrl(draft.picture);
	/** The sign that a name suggests, until somebody chooses one. */
	useEffect(() => {
		if (isIconOwn) return;
		let isAsked = true;
		runtime.suggestVaultIcon(draft.name).then(
			(icon) => isAsked && setDraft((now) => ({ ...now, icon })),
			() => {},
		);
		return () => {
			isAsked = false;
		};
	}, [runtime, draft.name, isIconOwn]);

	const choosePicture = (file: File | undefined) => {
		if (file && isPictureFine(file)) change({ picture: file });
	};
	const save = async () => {
		if (isSaving || isNameless) return;
		if (!isShortFormFine(draft.shortForm)) {
			setIsShortFormWrong(true);
			document.getElementById("vault-short-form")?.focus();
			return;
		}
		setIsSaving(true);
		try {
			const name = draft.name.trim();
			// Whoever is faster than the suggestion gets the one for the whole name too.
			const icon = isIconOwn
				? draft.icon
				: await runtime.suggestVaultIcon(name).catch(() => draft.icon);
			await onSave({ ...draft, name, icon }, start);
		} finally {
			setIsSaving(false);
		}
	};

	return (
		<form
			noValidate
			data-testid={testId}
			onSubmit={(event) => {
				event.preventDefault();
				void save();
			}}
			className="grid gap-2 phone:flex phone:flex-1 phone:flex-col phone:gap-2.5"
		>
			<Still isStill={isSaving}>
				<NameField
					id="vault-name"
					autoFocus
					label={m.item_value_name()}
					placeholder={m.vault_name_ask()}
					value={draft.name}
					onValueChange={(name) => change({ name })}
					picture={
						<button
							type="button"
							aria-expanded={isLookOpen}
							aria-label={m.vault_look_change()}
							title={m.vault_look_change()}
							data-testid="vault-look-button"
							onClick={() => setIsLookOpen(!isLookOpen)}
							onDragOver={(event) => event.preventDefault()}
							onDrop={(event) => {
								event.preventDefault();
								choosePicture(event.dataTransfer.files[0]);
							}}
							className="group/face relative rounded-mark text-ink"
						>
							<VaultSign
								vault={{
									color: draft.color,
									icon: draft.icon,
									imageUrl: pictureUrl,
								}}
								look="tile"
								className="size-18 transition-[filter] group-hover/face:brightness-106 [&_svg]:size-8"
							/>
							<span className="absolute -right-1.5 -bottom-1.5 grid size-6 place-items-center rounded-full bg-key text-ink-soft shadow-[var(--shadow-key),0_0_0_3px_var(--color-sheet-end)] group-hover/face:text-ink [&_svg]:size-3">
								<IconPencil />
							</span>
						</button>
					}
				/>
				{isLookOpen && (
					<Look
						draft={draft}
						onChange={(look) => {
							if (look.icon) setIsIconOwn(true);
							change(look);
						}}
						onChoosePicture={choosePicture}
					/>
				)}
				<ShortFormLine
					value={draft.shortForm}
					onChange={(shortForm) => {
						setIsShortFormWrong(false);
						change({ shortForm });
					}}
					vaultId={vaultId}
					isWrong={isShortFormWrong}
				/>
				{children}
			</Still>
			<DialogFooter className="mt-1 phone:mt-auto">
				<Button onClick={onCancel} disabled={isSaving} className="phone:hidden">
					{m.cancel()}
				</Button>
				<Button
					type="submit"
					variant="main"
					disabled={isNameless}
					busy={isSaving && m.form_saving()}
					data-testid="vault-save-button"
				>
					{saveLabel}
				</Button>
			</DialogFooter>
		</form>
	);
}

const colorName: Record<
	SignColor,
	(m: ReturnType<typeof useI18n>["m"]) => string
> = {
	teal: (m) => m.color_teal(),
	blue: (m) => m.color_blue(),
	green: (m) => m.color_green(),
	ochre: (m) => m.color_ochre(),
	orange: (m) => m.color_orange(),
	red: (m) => m.color_red(),
	pink: (m) => m.color_pink(),
	gray: (m) => m.color_gray(),
};

function Look({
	draft: { color, icon, picture },
	onChange,
	onChoosePicture,
}: {
	draft: VaultDraft;
	onChange: (look: Partial<VaultDraft>) => void;
	onChoosePicture: (file: File | undefined) => void;
}) {
	const { m } = useI18n();
	const file = useRef<HTMLInputElement>(null);
	const hasPicture = picture !== null;
	return (
		<FieldGroup label={m.vault_look()} hasLines className="pt-1">
			<div className="grid flex-1 gap-2 pl-inset phone:pl-0">
				<ColorChoice
					label={m.vault_color()}
					value={color}
					onChange={(next) => onChange({ color: next })}
					nameOf={(each) => colorName[each](m)}
				/>
				<SignChoice
					label={m.vault_sign()}
					value={hasPicture ? null : icon}
					onChange={(next) => onChange({ icon: next, picture: null })}
					options={vaultIcons.map(({ value, label, Icon }) => ({
						value,
						label: label(m),
						sign: <Icon />,
					}))}
				/>
				<Button
					variant="quiet"
					onClick={() =>
						hasPicture ? onChange({ picture: null }) : file.current?.click()
					}
					className="-ml-1 justify-self-start font-quiet"
				>
					<IconImage />
					{hasPicture ? m.picture_remove() : m.picture_own()}
				</Button>
				<input
					ref={file}
					type="file"
					hidden
					accept={PICTURE_ACCEPT}
					onChange={({ target }) => {
						onChoosePicture(target.files?.[0]);
						target.value = "";
					}}
				/>
			</div>
		</FieldGroup>
	);
}
