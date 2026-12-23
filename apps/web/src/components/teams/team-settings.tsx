import { isConnectionRequired } from "@bittery/client-runtime/presentation";
import {
	useRuntimeSetTeamImage,
	useRuntimeUpdateTeam,
} from "@bittery/client-runtime/react";
import { formatDate } from "@bittery/i18n/format/browser";
import { apiQueryKeys } from "@bittery/shared/api-query";
import {
	Avatar,
	AvatarFallback,
	AvatarImage,
	Button,
	Card,
	CardContent,
	Input,
	isPictureFile,
	Label,
	PICTURE_ACCEPT,
	Separator,
	toast,
} from "@bittery/ui";
import {
	IconTriangleAlert as AlertTriangle,
	IconCalendar as Calendar,
	IconSettings as Settings,
	IconUpload as Upload,
	IconX as X,
} from "@bittery/ui/icons";
import { useRef, useState } from "react";
import { useI18n } from "@/providers/i18n-provider";
import { DeleteTeamDialog } from "./delete-team-dialog";
import { LeaveTeamDialog } from "./leave-team-dialog";

/** The Team page's own reads, refreshed with the Runtime's Team reads after a rename. */
const TEAM_PAGE_KEYS = [apiQueryKeys.teams.all];

/** Core's Team name bound (`MAX_TEAM_NAME_CHARS`); the Server sets none of its own. */
const TEAM_NAME_MAX_LENGTH = 200;

/** The Server's bound for a Team picture. */
const TEAM_IMAGE_MAX_BYTES = 5 * 1024 * 1024;

interface TeamSettingsProps {
	teamId: string;
	teamName: string;
	userRole: string;
	imageUrl?: string | null;
	createdAt: Date | string;
	updatedAt: Date | string;
	isSelfHostedMode?: boolean;
}

export function TeamSettings({
	teamId,
	teamName,
	userRole,
	imageUrl,
	createdAt,
	updatedAt,
	isSelfHostedMode = false,
}: TeamSettingsProps) {
	const [isEditing, setIsEditing] = useState(false);
	const [name, setName] = useState(teamName);
	const fileInputRef = useRef<HTMLInputElement>(null);
	const uploadAvatar = useRuntimeSetTeamImage(TEAM_PAGE_KEYS);
	const removeAvatar = useRuntimeSetTeamImage(TEAM_PAGE_KEYS);
	const isUploading = uploadAvatar.isPending;
	const isRemoving = removeAvatar.isPending;
	const { m } = useI18n();

	const isOwner = userRole === "owner";
	const canEdit = isOwner || userRole === "admin";

	// A closed, online-only Runtime command. After every answered outcome it refreshes the
	// Team administration reads and the Team page (`teams.all`), since a lost or refused reply
	// leaves the name unknown.
	const updateMutation = useRuntimeUpdateTeam(TEAM_PAGE_KEYS);

	const handleStartEdit = () => {
		setName(teamName);
		setIsEditing(true);
	};

	const handleSave = () => {
		if (!name.trim()) return;
		updateMutation.mutate(
			{ teamId, name: name.trim() },
			{
				onSuccess: async () => {
					toast.success(m.team_settings_toast_name_updated());
					setIsEditing(false);
				},
				onError: (error) => {
					toast.error(
						isConnectionRequired(error)
							? m.server_command_offline()
							: error instanceof Error
								? error.message
								: m.server_read_failed_description(),
					);
				},
			},
		);
	};

	const handleCancel = () => {
		setName(teamName);
		setIsEditing(false);
	};

	const handleFileSelect = (event: React.ChangeEvent<HTMLInputElement>) => {
		const file = event.target.files?.[0];
		// The same file can be chosen again after a failure.
		event.target.value = "";
		if (!file) return;
		if (!isPictureFile(file)) {
			toast.error(m.team_settings_error_avatar_invalid_file_type());
			return;
		}
		if (file.size > TEAM_IMAGE_MAX_BYTES) {
			toast.error(m.team_settings_error_avatar_file_too_large());
			return;
		}
		uploadAvatar.mutate(
			{ teamId, file },
			{
				onSuccess: () => toast.success(m.team_settings_toast_avatar_updated()),
				onError: (error) =>
					toast.error(
						isConnectionRequired(error)
							? m.server_command_offline()
							: m.team_settings_toast_avatar_upload_failed(),
					),
			},
		);
	};

	const handleRemoveAvatar = () => {
		removeAvatar.mutate(
			{ teamId, file: null },
			{
				onSuccess: () => toast.success(m.team_settings_toast_avatar_removed()),
				onError: (error) =>
					toast.error(
						isConnectionRequired(error)
							? m.server_command_offline()
							: m.team_settings_toast_avatar_remove_failed(),
					),
			},
		);
	};

	const getTeamInitials = () => {
		return teamName
			.split(" ")
			.map((word) => word[0])
			.join("")
			.toUpperCase()
			.slice(0, 2);
	};

	return (
		<div className="space-y-6">
			{/* General Settings */}
			<Card className="overflow-hidden border-border/70 pt-0">
				<CardContent className="p-0">
					{/* Settings header */}
					<div className="border-b bg-muted/30 px-6 py-4">
						<div className="flex items-center gap-2.5">
							<div className="inline-flex size-8 items-center justify-center rounded-lg border bg-background text-muted-foreground">
								<Settings className="h-4 w-4" />
							</div>
							<div>
								<h3 className="font-semibold text-sm">
									{m.team_settings_general_title()}
								</h3>
								<p className="text-muted-foreground text-xs">
									{m.team_settings_general_description()}
								</p>
							</div>
						</div>
					</div>

					<div className="space-y-6 p-6">
						{/* Team Avatar & Name Row */}
						<div className="flex flex-col gap-6 sm:flex-row sm:items-start">
							{/* Avatar Section */}
							<div className="flex flex-col items-center gap-3">
								<Avatar className="h-20 w-20 rounded-xl border shadow-sm">
									{imageUrl && <AvatarImage src={imageUrl} alt={teamName} />}
									<AvatarFallback className="rounded-xl text-xl">
										{getTeamInitials()}
									</AvatarFallback>
								</Avatar>
								{canEdit && (
									<div className="flex gap-1.5">
										<Button
											variant="outline"
											size="sm"
											className="h-7 px-2.5 text-xs"
											onClick={() => fileInputRef.current?.click()}
											disabled={isUploading || isRemoving}
										>
											<Upload className="mr-1.5 h-3.5 w-3.5" />
											{isUploading
												? m.team_settings_avatar_button_uploading()
												: m.team_settings_avatar_button_upload()}
										</Button>
										{imageUrl && (
											<Button
												variant="outline"
												size="sm"
												className="h-7 px-2.5 text-xs"
												onClick={handleRemoveAvatar}
												disabled={isUploading || isRemoving}
											>
												<X className="mr-1.5 h-3.5 w-3.5" />
												{isRemoving
													? m.team_settings_avatar_button_removing()
													: m.team_settings_avatar_button_remove()}
											</Button>
										)}
									</div>
								)}
								<p className="text-center text-[10px] text-muted-foreground">
									{m.team_settings_avatar_hint()}
								</p>
								<input
									ref={fileInputRef}
									type="file"
									accept={PICTURE_ACCEPT}
									data-testid="team-avatar-input"
									onChange={handleFileSelect}
									className="hidden"
								/>
							</div>

							{/* Name Section */}
							<div className="flex-1 space-y-4">
								<div className="space-y-2">
									<Label
										htmlFor="teamName"
										className="font-medium text-muted-foreground text-xs uppercase tracking-[0.12em]"
									>
										{m.team_settings_field_team_name()}
									</Label>
									{isEditing ? (
										<div className="flex gap-2">
											<Input
												id="teamName"
												maxLength={TEAM_NAME_MAX_LENGTH}
												value={name}
												onChange={(e) => setName(e.target.value)}
												placeholder={m.team_settings_placeholder_team_name()}
												className="h-9"
											/>
											<Button
												size="sm"
												onClick={handleSave}
												disabled={updateMutation.isPending || !name.trim()}
											>
												{updateMutation.isPending
													? m.team_settings_button_saving()
													: m.team_settings_button_save()}
											</Button>
											<Button
												variant="outline"
												size="sm"
												onClick={handleCancel}
											>
												{m.team_common_action_cancel()}
											</Button>
										</div>
									) : (
										<div className="flex items-center gap-2.5">
											<span className="font-medium text-lg">{teamName}</span>
											{canEdit && (
												<Button
													variant="outline"
													size="sm"
													className="h-7 px-2.5 text-xs"
													onClick={handleStartEdit}
												>
													{m.team_settings_button_edit()}
												</Button>
											)}
										</div>
									)}
								</div>

								<Separator />

								{/* Team Metadata */}
								<div className="grid gap-4 sm:grid-cols-2">
									<div className="flex items-center gap-3 rounded-lg border bg-background/70 p-3">
										<div className="inline-flex size-8 items-center justify-center rounded-md bg-muted/60 text-muted-foreground">
											<Calendar className="h-4 w-4" />
										</div>
										<div>
											<p className="text-[10px] text-muted-foreground uppercase tracking-[0.12em]">
												{m.team_settings_metadata_created()}
											</p>
											<p className="font-medium text-sm">
												{formatDate(createdAt, {
													month: "short",
													day: "numeric",
													year: "numeric",
												})}
											</p>
										</div>
									</div>
									<div className="flex items-center gap-3 rounded-lg border bg-background/70 p-3">
										<div className="inline-flex size-8 items-center justify-center rounded-md bg-muted/60 text-muted-foreground">
											<Calendar className="h-4 w-4" />
										</div>
										<div>
											<p className="text-[10px] text-muted-foreground uppercase tracking-[0.12em]">
												{m.team_settings_metadata_last_updated()}
											</p>
											<p className="font-medium text-sm">
												{formatDate(updatedAt, {
													month: "short",
													day: "numeric",
													year: "numeric",
												})}
											</p>
										</div>
									</div>
								</div>
							</div>
						</div>
					</div>
				</CardContent>
			</Card>

			{/* Danger Zone */}
			{!isSelfHostedMode && (
				<Card className="overflow-hidden border-destructive/30 pt-0">
					<CardContent className="p-0">
						<div className="border-destructive/20 border-b bg-destructive/5 px-6 py-4">
							<div className="flex items-center gap-2.5">
								<div className="inline-flex size-8 items-center justify-center rounded-lg border border-destructive/25 bg-destructive/10 text-destructive">
									<AlertTriangle className="h-4 w-4" />
								</div>
								<div>
									<h3 className="font-semibold text-destructive text-sm">
										{m.team_settings_danger_title()}
									</h3>
									<p className="text-muted-foreground text-xs">
										{m.team_settings_danger_description()}
									</p>
								</div>
							</div>
						</div>

						<div className="space-y-4 p-6">
							{/* Leave Team (for non-owners) */}
							{!isOwner && (
								<div className="flex flex-col gap-3 rounded-lg border bg-background/70 p-4 sm:flex-row sm:items-center sm:justify-between">
									<div className="space-y-0.5">
										<span className="font-medium text-sm">
											{m.team_settings_danger_leave_title()}
										</span>
										<p className="text-muted-foreground text-xs">
											{m.team_settings_danger_leave_description()}
										</p>
									</div>
									<LeaveTeamDialog teamId={teamId} teamName={teamName} />
								</div>
							)}

							{/* Delete Team (for owners only) */}
							{isOwner && (
								<div className="flex flex-col gap-3 rounded-lg border bg-background/70 p-4 sm:flex-row sm:items-center sm:justify-between">
									<div className="space-y-0.5">
										<span className="font-medium text-sm">
											{m.team_settings_danger_delete_title()}
										</span>
										<p className="text-muted-foreground text-xs">
											{m.team_settings_danger_delete_description()}
										</p>
									</div>
									<DeleteTeamDialog teamId={teamId} teamName={teamName} />
								</div>
							)}
						</div>
					</CardContent>
				</Card>
			)}
		</div>
	);
}
