import type { EmergencyKit } from "@bittery/client-runtime/client";
import { useI18n } from "@bittery/i18n/react";
import { Button } from "@bittery/ui";
import { IconDownload } from "@bittery/ui/icons";
import { type ReactNode, useState } from "react";
import { KitPicture, KitSheet } from "../kit/kit-sheet";
import { areLastCharacters, LastCharactersField } from "../kit/last-characters";
import { useSaveKit } from "../kit/use-save-kit";
import {
	OutsideForm,
	OutsidePage,
	PageHead,
	QuietLinks,
	quietLink,
	SmallPrint,
} from "./outside-page";
import { useAttempt } from "./use-attempt";

/** The last step. The keys are shown now and never again, so the way on opens once they are saved. */
export function KitStep({
	title,
	text,
	step,
	kit,
	name,
	notice,
	busy,
	onDone,
}: {
	title: string;
	text: string;
	step: readonly [step: number, of: number];
	kit: EmergencyKit;
	/** Whose kit it is. */
	name: string;
	/** What went wrong before. */
	notice?: ReactNode;
	busy?: string | false;
	/** With the end of the Secret Key, if somebody has looked at the sheet, else `null`. */
	onDone: (lastCharacters: string | null) => void;
}) {
	const { m } = useI18n();
	const saveKit = useSaveKit();
	const saving = useAttempt();
	const [isSaved, setIsSaved] = useState(false);
	const save = () =>
		saving.run(async () => {
			if (await saveKit(kit, name)) setIsSaved(true);
		});

	if (isSaved)
		return (
			<OutsidePage beside={<KitPicture asked="secretKey" />}>
				<CheckKit
					step={step}
					secretKey={kit.secretKey ?? ""}
					busy={busy}
					onDone={onDone}
					onSaveAgain={save}
				/>
			</OutsidePage>
		);
	return (
		<OutsidePage beside={<KitSheet kit={kit} owner={name} />} showsAllOfBeside>
			{notice}
			<PageHead title={title} step={step} hasFocus>
				{text}
			</PageHead>
			<Button
				variant="main"
				size="wide"
				busy={saving.isRunning && m.kit_download_busy()}
				onClick={save}
				data-testid="kit-download"
			>
				<IconDownload />
				{m.kit_download()}
			</Button>
			<SmallPrint>{m.kit_note()}</SmallPrint>
		</OutsidePage>
	);
}

function CheckKit({
	step,
	secretKey,
	busy,
	onDone,
	onSaveAgain,
}: {
	step: readonly [step: number, of: number];
	secretKey: string;
	busy?: string | false;
	onDone: (lastCharacters: string | null) => void;
	onSaveAgain: () => void;
}) {
	const { m } = useI18n();
	const [typed, setTyped] = useState("");
	const [isWrong, setIsWrong] = useState(false);
	return (
		<>
			<PageHead title={m.kit_check_title()} step={step}>
				{m.kit_check_text()}
			</PageHead>
			<OutsideForm
				testId="kit-check-form"
				onSubmit={() => {
					if (areLastCharacters(typed, secretKey)) return onDone(typed);
					setIsWrong(true);
					document.getElementById("last-characters")?.focus();
				}}
			>
				<LastCharactersField
					isTall
					value={typed}
					onChange={(next) => {
						setIsWrong(false);
						setTyped(next);
					}}
					error={isWrong ? m.kit_check_wrong() : undefined}
				/>
				<Button
					type="submit"
					variant="main"
					size="wide"
					busy={busy}
					data-testid="kit-done"
				>
					{m.kit_open()}
				</Button>
			</OutsideForm>
			<QuietLinks>
				<button
					type="button"
					onClick={onSaveAgain}
					disabled={Boolean(busy)}
					className={quietLink}
				>
					{m.kit_download_again()}
				</button>
				<button
					type="button"
					onClick={() => onDone(null)}
					disabled={Boolean(busy)}
					className={quietLink}
					data-testid="kit-later"
				>
					{m.later()}
				</button>
			</QuietLinks>
		</>
	);
}
