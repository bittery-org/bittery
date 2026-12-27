import { errorText, isCancelled } from "@bittery/client-runtime/presentation";
import type { TeamPageData } from "@bittery/client-runtime/protocol";
import {
	useRuntimeSetTeamImage,
	useRuntimeUpdateTeam,
} from "@bittery/client-runtime/react";
import { useI18n } from "@bittery/i18n/react";
import {
	Avatar,
	Button,
	DialogFooter,
	Field,
	FieldGroup,
	Input,
	Paper,
	PaperHeading,
	PICTURE_ACCEPT,
	Row,
	Still,
} from "@bittery/ui";
import { IconChevronDown, IconImage } from "@bittery/ui/icons";
import { useRef, useState } from "react";
import { useChangeLoss } from "../frame/leaving";
import { useToast } from "../frame/messages";
import { useServerPicture } from "../platform";
import { isPictureFine, type Picture, usePictureUrl } from "../vaults/picture";
import { TEAM_KEYS } from "./use-team";

type TeamDetails = NonNullable<TeamPageData["team"]>;

/** Core takes no longer one. */
const LONGEST_NAME = 200;

/** What the Team is called and how it looks. Whoever is invited reads it first. */
export function TeamRow({
	team,
	isOpen,
	onOpen,
	onClose,
	onSaved,
}: {
	team: TeamDetails;
	isOpen: boolean;
	onOpen: () => void;
	onClose: () => void;
	/** Nothing is left that could be lost. */
	onSaved: () => void;
}) {
	const { m } = useI18n();
	return (
		<>
			<PaperHeading>{m.team_itself()}</PaperHeading>
			<Paper aria-label={m.team_itself()}>
				<Row
					id="team"
					testId="team-row"
					picture={
						<Avatar
							name={team.name}
							picture={useServerPicture(team.imageUrl)}
							className="rounded-mark"
						/>
					}
					title={team.name}
					titleText={team.name}
					detail={m.team_itself_text()}
					actions={
						<IconChevronDown className="pointer-events-none size-3.5 text-ink-quiet" />
					}
					onOpen={onOpen}
					card={
						isOpen
							? {
									under: m.team_itself_text(),
									content: (
										<TeamForm
											team={team}
											onSaved={onSaved}
											onCancel={onClose}
										/>
									),
									onClose,
									backWord: m.cancel(),
									testId: "team-card",
								}
							: null
					}
				/>
			</Paper>
		</>
	);
}

function TeamForm({
	team,
	onSaved,
	onCancel,
}: {
	team: TeamDetails;
	onSaved: () => void;
	onCancel: () => void;
}) {
	const { m } = useI18n();
	const toast = useToast();
	const file = useRef<HTMLInputElement>(null);
	const [name, setName] = useState(team.name);
	const [picture, setPicture] = useState<Picture>(team.imageUrl);
	const pictureUrl = useServerPicture(usePictureUrl(picture));
	const rename = useRuntimeUpdateTeam(TEAM_KEYS);
	const setImage = useRuntimeSetTeamImage(TEAM_KEYS);
	const isSaving = rename.isPending || setImage.isPending;
	useChangeLoss(
		(name !== team.name && m.team_name()) ||
			(picture !== team.imageUrl && m.team_picture()),
	);
	const save = async () => {
		const written = name.trim();
		if (written === "" || isSaving) return;
		try {
			if (written !== team.name)
				await rename.mutateAsync({ teamId: team.id, name: written });
			if (picture !== team.imageUrl)
				await setImage.mutateAsync({
					teamId: team.id,
					file: picture instanceof File ? picture : null,
				});
			onSaved();
			toast(m.team_saved());
		} catch (error) {
			if (!isCancelled(error))
				toast.error(errorText(error, m.error_image_refused()));
		}
	};
	return (
		<form
			noValidate
			onSubmit={(event) => {
				event.preventDefault();
				void save();
			}}
			className="grid gap-2 [--form-label:var(--spacing-label)] phone:flex phone:flex-1 phone:flex-col phone:gap-2.5"
		>
			<Still isStill={isSaving}>
				<Field label={m.team_name()}>
					<Input
						id="team-name"
						data-first-focus=""
						maxLength={LONGEST_NAME}
						value={name}
						onValueChange={setName}
					/>
				</Field>
				<FieldGroup label={m.team_picture()}>
					<div className="flex items-center gap-1 pl-inset phone:pl-0">
						<Avatar
							name={name}
							picture={pictureUrl}
							className="size-9 rounded-mark"
						/>
						<Button
							variant="quiet"
							onClick={() =>
								picture ? setPicture(null) : file.current?.click()
							}
							className="font-quiet"
						>
							<IconImage />
							{picture ? m.picture_remove() : m.picture_own()}
						</Button>
						<input
							ref={file}
							type="file"
							hidden
							accept={PICTURE_ACCEPT}
							data-testid="team-picture-input"
							onChange={({ target }) => {
								const [chosen] = target.files ?? [];
								if (chosen && isPictureFine(chosen)) setPicture(chosen);
								target.value = "";
							}}
						/>
					</div>
				</FieldGroup>
			</Still>
			<DialogFooter className="mt-1">
				<Button onClick={onCancel} className="phone:hidden">
					{m.cancel()}
				</Button>
				<Button
					type="submit"
					variant="main"
					disabled={name.trim() === ""}
					busy={isSaving && m.form_saving()}
				>
					{m.save()}
				</Button>
			</DialogFooter>
		</form>
	);
}
