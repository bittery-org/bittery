import type { RuntimeDeviceSession } from "@bittery/client-runtime/client";
import {
	isConnectionRequired,
	serverReadKey,
} from "@bittery/client-runtime/presentation";
import {
	DEVICE_SESSIONS_RESOURCE,
	useRuntimeDeviceSessionCommands,
	useRuntimeDeviceSessions,
} from "@bittery/client-runtime/react";
import {
	AlertDialog,
	AlertDialogCancel,
	AlertDialogContent,
	AlertDialogDescription,
	AlertDialogFooter,
	AlertDialogHeader,
	AlertDialogTitle,
	AlertDialogTrigger,
	Badge,
	Button,
	Dialog,
	DialogContent,
	DialogDescription,
	DialogFooter,
	DialogHeader,
	DialogTitle,
	DialogTrigger,
	Input,
	Label,
	Skeleton,
	toast,
} from "@bittery/ui";
import {
	IconPencil as Edit2,
	IconNetwork as Extension,
	IconEarth as Globe,
	IconLogOut as LogOut,
	IconSquareTerminal as Monitor,
	IconSmartphone as Smartphone,
} from "@bittery/ui/icons";
import { useQueryClient } from "@tanstack/react-query";
import { useState } from "react";
import { ServerReadUnavailable } from "@/components/server-read-route-error";
import { useI18n } from "@/providers/i18n-provider";

type Messages = ReturnType<typeof useI18n>["m"];
type Session = RuntimeDeviceSession;
type SessionCommands = ReturnType<typeof useRuntimeDeviceSessionCommands>;

/**
 * Offline is its own answer: nothing was queued, and a command whose reply was lost may or
 * may not have applied. Both are idempotent, so the user simply repeats it once online.
 */
function commandFailed(error: unknown, failed: string, m: Messages) {
	toast.error(
		isConnectionRequired(error)
			? m.settings_devices_toast_connection_required()
			: failed,
	);
}

// Platform icons
function getPlatformIcon(platform?: string | null) {
	switch (platform) {
		case "ios":
		case "android":
			return <Smartphone className="h-4 w-4" />;
		case "desktop":
			return <Monitor className="h-4 w-4" />;
		case "extension":
			return <Extension className="h-4 w-4" />;
		default:
			return <Globe className="h-4 w-4" />;
	}
}

function getPlatformLabel(platform: string | null | undefined, m: Messages) {
	switch (platform) {
		case "web":
			return m.settings_devices_platform_web();
		case "desktop":
			return m.settings_devices_platform_desktop();
		case "extension":
			return m.settings_devices_platform_extension();
		case "ios":
			return m.settings_devices_platform_ios();
		case "android":
			return m.settings_devices_platform_android();
		default:
			return m.settings_devices_platform_unknown();
	}
}

function formatDeviceDisplayLocalized(
	device: Session,
	m: Messages,
): { title: string; subtitle: string } {
	const title = device.deviceName ?? m.settings_devices_common_unknown_device();

	const parts: string[] = [];
	if (device.osName) {
		parts.push(
			device.osVersion ? `${device.osName} ${device.osVersion}` : device.osName,
		);
	}
	if (device.browserName && device.browserVersion) {
		parts.push(`${device.browserName} ${device.browserVersion}`);
	}

	const subtitle =
		parts.length > 0 ? parts.join(" - ") : getPlatformLabel(device.platform, m);

	return { title, subtitle };
}

function formatLastActiveLocalized(
	lastActive: Date,
	locale: string,
	m: Messages,
): string {
	const now = new Date();
	const diffMs = now.getTime() - lastActive.getTime();
	const diffMins = Math.floor(diffMs / 60_000);
	const diffHours = Math.floor(diffMs / 3_600_000);
	const diffDays = Math.floor(diffMs / 86_400_000);

	if (Number.isNaN(lastActive.getTime()) || diffMins < 1) {
		return m.settings_devices_last_active_just_now();
	}
	if (diffMins < 60) {
		return diffMins === 1
			? m.settings_devices_last_active_minutes_single({ count: diffMins })
			: m.settings_devices_last_active_minutes_plural({ count: diffMins });
	}
	if (diffHours < 24) {
		return diffHours === 1
			? m.settings_devices_last_active_hours_single({ count: diffHours })
			: m.settings_devices_last_active_hours_plural({ count: diffHours });
	}
	if (diffDays < 7) {
		return diffDays === 1
			? m.settings_devices_last_active_days_single({ count: diffDays })
			: m.settings_devices_last_active_days_plural({ count: diffDays });
	}

	return new Intl.DateTimeFormat(locale, {
		month: "short",
		day: "numeric",
		year:
			lastActive.getFullYear() !== now.getFullYear() ? "numeric" : undefined,
	}).format(lastActive);
}

function RenameDeviceDialog({
	session,
	commands,
}: {
	session: Session;
	commands: SessionCommands;
}) {
	const { m } = useI18n();
	const [open, setOpen] = useState(false);
	const [deviceName, setDeviceName] = useState(session.deviceName || "");
	const renameMutation = commands.rename;

	const handleSubmit = (e: React.FormEvent) => {
		e.preventDefault();
		if (!deviceName.trim()) {
			toast.error(m.settings_devices_toast_device_name_required());
			return;
		}
		renameMutation.mutate(
			{ sessionId: session.id, deviceName: deviceName.trim() },
			{
				onSuccess: () => {
					toast.success(m.settings_devices_toast_rename_success());
					setOpen(false);
				},
				onError: (error) =>
					commandFailed(error, m.settings_devices_toast_rename_failed(), m),
			},
		);
	};

	return (
		<Dialog open={open} onOpenChange={setOpen}>
			<DialogTrigger asChild>
				<Button variant="ghost" size="icon" className="h-8 w-8">
					<Edit2 className="h-4 w-4" />
				</Button>
			</DialogTrigger>
			<DialogContent>
				<form onSubmit={handleSubmit}>
					<DialogHeader>
						<DialogTitle>
							{m.settings_devices_rename_dialog_title()}
						</DialogTitle>
						<DialogDescription>
							{m.settings_devices_rename_dialog_description()}
						</DialogDescription>
					</DialogHeader>
					<div className="py-4">
						<Label htmlFor="deviceName">
							{m.settings_devices_rename_dialog_field_device_name()}
						</Label>
						<Input
							id="deviceName"
							value={deviceName}
							onChange={(e) => setDeviceName(e.target.value)}
							placeholder={m.settings_devices_rename_dialog_placeholder_device_name()}
							className="mt-2"
							autoFocus
						/>
					</div>
					<DialogFooter>
						<Button
							type="button"
							variant="outline"
							onClick={() => setOpen(false)}
						>
							{m.settings_common_action_cancel()}
						</Button>
						<Button type="submit" disabled={commands.isPending(session.id)}>
							{commands.isPending(session.id)
								? m.settings_devices_rename_dialog_action_saving()
								: m.settings_devices_rename_dialog_action_submit()}
						</Button>
					</DialogFooter>
				</form>
			</DialogContent>
		</Dialog>
	);
}

function RevokeDeviceDialog({
	session,
	commands,
}: {
	session: Session;
	commands: SessionCommands;
}) {
	const { m } = useI18n();
	const [open, setOpen] = useState(false);
	const revokeMutation = commands.revoke;
	const revoke = () =>
		revokeMutation.mutate(
			{ sessionId: session.id },
			{
				onSuccess: (answer) => {
					// Core never revokes the Session this Device runs on; SignOut is its path.
					if (answer.type === "currentDeviceSessionRevokeRefused")
						toast.error(m.settings_devices_toast_revoke_current_refused());
					else toast.success(m.settings_devices_toast_revoke_success());
					setOpen(false);
				},
				onError: (error) =>
					commandFailed(error, m.settings_devices_toast_revoke_failed(), m),
			},
		);

	const { title } = formatDeviceDisplayLocalized(session, m);

	return (
		<AlertDialog open={open} onOpenChange={setOpen}>
			<AlertDialogTrigger asChild>
				<Button
					variant="ghost"
					size="icon"
					className="h-8 w-8 text-destructive hover:text-destructive"
					data-testid="revoke-device-button"
					data-device-id={session.id}
				>
					<LogOut className="h-4 w-4" />
				</Button>
			</AlertDialogTrigger>
			<AlertDialogContent>
				<AlertDialogHeader>
					<AlertDialogTitle>
						{m.settings_devices_revoke_dialog_title()}
					</AlertDialogTitle>
					<AlertDialogDescription>
						{m.settings_devices_revoke_dialog_description_prefix()}{" "}
						<strong>{title}</strong>{" "}
						{m.settings_devices_revoke_dialog_description_suffix()}
					</AlertDialogDescription>
				</AlertDialogHeader>
				<AlertDialogFooter>
					<AlertDialogCancel>
						{m.settings_common_action_cancel()}
					</AlertDialogCancel>
					<Button
						variant="destructive"
						onClick={revoke}
						disabled={commands.isPending(session.id)}
					>
						{commands.isPending(session.id)
							? m.settings_devices_revoke_dialog_action_revoking()
							: m.settings_devices_revoke_dialog_action_submit()}
					</Button>
				</AlertDialogFooter>
			</AlertDialogContent>
		</AlertDialog>
	);
}

function DeviceCard({
	session,
	commands,
}: {
	session: Session;
	commands: SessionCommands;
}) {
	const { m, locale } = useI18n();
	const { title, subtitle } = formatDeviceDisplayLocalized(session, m);
	const lastActive = formatLastActiveLocalized(
		new Date(session.lastActiveAt),
		locale,
		m,
	);

	return (
		<div
			className={`flex items-center gap-3 rounded-xl border bg-card p-4 ${session.isCurrentSession ? "border-primary/40" : ""}`}
			data-testid="device-row"
			data-device-id={session.id}
			data-device-current={session.isCurrentSession}
		>
			<div className="flex h-9 w-9 shrink-0 items-center justify-center rounded-lg bg-muted text-muted-foreground">
				{getPlatformIcon(session.platform)}
			</div>
			<div className="min-w-0 flex-1">
				<div className="flex flex-wrap items-center gap-1.5">
					<span className="truncate font-medium text-sm">{title}</span>
					{session.isCurrentSession && (
						<Badge variant="secondary" className="text-[10px]">
							{m.settings_devices_badge_current()}
						</Badge>
					)}
				</div>
				<p className="truncate text-muted-foreground text-xs">{subtitle}</p>
				<div className="mt-0.5 flex flex-wrap items-center gap-1.5 text-muted-foreground text-xs">
					<span>{lastActive}</span>
					{session.ipAddress && (
						<>
							<span className="opacity-40">·</span>
							<span className="font-mono">{session.ipAddress}</span>
						</>
					)}
				</div>
			</div>
			<div className="flex shrink-0 items-center gap-0.5">
				<RenameDeviceDialog session={session} commands={commands} />
				{!session.isCurrentSession && (
					<RevokeDeviceDialog session={session} commands={commands} />
				)}
			</div>
		</div>
	);
}

function DeviceListSkeleton() {
	return (
		<div className="space-y-2">
			{[1, 2, 3].map((i) => (
				<div
					key={i}
					className="flex items-center gap-3 rounded-xl border bg-card p-4"
				>
					<Skeleton className="h-9 w-9 shrink-0 rounded-lg" />
					<div className="flex-1 space-y-1.5">
						<Skeleton className="h-4 w-32" />
						<Skeleton className="h-3 w-48" />
						<Skeleton className="h-3 w-20" />
					</div>
				</div>
			))}
		</div>
	);
}

export function DeviceManagement() {
	const { m } = useI18n();
	const queryClient = useQueryClient();
	const devicesRead = useRuntimeDeviceSessions();
	// One command owner for every row: a revoked row unmounting cannot abort its own command.
	const commands = useRuntimeDeviceSessionCommands();

	if (devicesRead.status === "loading" || devicesRead.status === "locked") {
		return <DeviceListSkeleton />;
	}

	if (devicesRead.status === "offline" || devicesRead.status === "failed") {
		return (
			<ServerReadUnavailable
				offline={devicesRead.status === "offline"}
				onRetry={() =>
					void queryClient.invalidateQueries({
						queryKey: serverReadKey(DEVICE_SESSIONS_RESOURCE),
					})
				}
			/>
		);
	}

	const devices = devicesRead.data;

	if (devices.length === 0) {
		return (
			<div className="py-8 text-center text-muted-foreground">
				{m.settings_devices_list_empty()}
			</div>
		);
	}

	// Sort to show current session first
	const sortedDevices = [...devices].sort((a, b) => {
		if (a.isCurrentSession) return -1;
		if (b.isCurrentSession) return 1;
		return Date.parse(b.lastActiveAt) - Date.parse(a.lastActiveAt);
	});

	return (
		<div className="space-y-2">
			{sortedDevices.map((session) => (
				<DeviceCard key={session.id} session={session} commands={commands} />
			))}
		</div>
	);
}
