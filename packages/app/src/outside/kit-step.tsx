import { useI18n } from "@bittery/i18n/react";
import { Button, toast } from "@bittery/ui";
import { IconDownload } from "@bittery/ui/icons";
import { type ReactNode, useState } from "react";
import { useAccountServer } from "./account-server";
import { downloadKit } from "./kit-file";
import { type KitKeys, KitPicture, KitSheet } from "./kit-sheet";
import {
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
	keys,
	owner,
	notice,
	busy,
	onDone,
}: {
	title: string;
	text: string;
	step: readonly [step: number, of: number];
	keys: KitKeys;
	/** Whose kit it is. */
	owner: readonly [name: string, email: string];
	/** What went wrong before. */
	notice?: ReactNode;
	busy?: string | false;
	onDone: () => void;
}) {
	const { m } = useI18n();
	const { url: serverUrl } = useAccountServer();
	const saving = useAttempt();
	const [isSaved, setIsSaved] = useState(false);

	const save = () =>
		saving.run(async () => {
			try {
				await downloadKit({ keys, owner, serverUrl });
				setIsSaved(true);
			} catch {
				toast.error(m.kit_download_failed());
			}
		});

	if (isSaved)
		return (
			<OutsidePage beside={<KitPicture asked="secretKey" />}>
				<PageHead title={m.kit_saved_title()} step={step} hasFocus>
					{m.kit_saved_text()}
				</PageHead>
				<Button
					variant="main"
					size="wide"
					busy={busy}
					onClick={onDone}
					data-testid="kit-done"
				>
					{m.kit_open()}
				</Button>
				<QuietLinks>
					<button
						type="button"
						onClick={save}
						disabled={Boolean(busy)}
						className={quietLink}
					>
						{m.kit_download_again()}
					</button>
				</QuietLinks>
			</OutsidePage>
		);
	return (
		<OutsidePage
			beside={<KitSheet keys={keys} owner={owner[0]} />}
			showsAllOfBeside
		>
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
