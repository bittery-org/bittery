import { useI18n } from "@bittery/i18n/react";
import {
	Button,
	ColorChoice,
	DialogFooter,
	FieldGroup,
	isPictureFile,
	NameField,
	PICTURE_ACCEPT,
	SignChoice,
	type SignColor,
	toast,
} from "@bittery/ui";
import { IconImage, IconPencil } from "@bittery/ui/icons";
import { type ReactNode, useEffect, useRef, useState } from "react";
import { isShortFormFine, ShortFormLine } from "./short-form";
import { iconFor, vaultIcons } from "./vault-icons";
import { VaultSign } from "./vault-look";

export interface VaultDraft {
	name: string;
	color: SignColor;
	icon: string;
	/** Empty if it has none. */
	shortForm: string;
	/** A file that somebody chose, what the Vault has already, or nothing. */
	picture: File | string | null;
}

/** What a Vault is called and how it looks, for a new one and for one that is there. */
export function VaultForm({
	start,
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
	/** What it throws is said by whoever saves. The form stays. */
	onSave: (draft: VaultDraft) => Promise<void>;
	onCancel: () => void;
	children?: ReactNode;
}) {
	const { m } = useI18n();
	const isNew = vaultId === undefined;
	const [draft, setDraft] = useState(start);
	const [isIconOwn, setIsIconOwn] = useState(!isNew);
	const [isLookOpen, setIsLookOpen] = useState(!isNew);
	const [isShortFormWrong, setIsShortFormWrong] = useState(false);
	const [isSaving, setIsSaving] = useState(false);
	const isNameless = draft.name.trim() === "";
	const change = (part: Partial<VaultDraft>) =>
		setDraft((now) => ({ ...now, ...part }));
	const pictureUrl = usePictureUrl(draft.picture);

	const choosePicture = (file: File | undefined) => {
		if (!file) return;
		if (!isPictureFile(file)) return toast.error(m.picture_wrong_kind());
		if (file.size > MOST_BYTES) return toast.error(m.picture_too_large());
		change({ picture: file });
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
			await onSave({ ...draft, name: draft.name.trim() });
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
			<NameField
				id="vault-name"
				autoFocus
				label={m.item_value_name()}
				placeholder={m.vault_name_ask()}
				value={draft.name}
				onValueChange={(name) =>
					change(isIconOwn ? { name } : { name, icon: iconFor(name) })
				}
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

const MOST_BYTES = 2 * 1024 * 1024;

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

/** A chosen file needs an address as long as it is shown. */
function usePictureUrl(picture: VaultDraft["picture"]): string | null {
	const [chosen, setChosen] = useState<{ file: File; url: string }>();
	useEffect(() => {
		if (!(picture instanceof File)) return;
		const url = URL.createObjectURL(picture);
		setChosen({ file: picture, url });
		return () => URL.revokeObjectURL(url);
	}, [picture]);
	if (!(picture instanceof File)) return picture;
	return chosen?.file === picture ? chosen.url : null;
}
