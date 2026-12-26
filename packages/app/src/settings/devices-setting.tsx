import { errorText, serverReadKey } from "@bittery/client-runtime/presentation";
import {
	DEVICE_SESSIONS_RESOURCE,
	useRuntimeDeviceSessionCommands,
	useRuntimeDeviceSessions,
} from "@bittery/client-runtime/react";
import { useI18n } from "@bittery/i18n/react";
import {
	announce,
	Button,
	IconButton,
	Input,
	Line,
	Lines,
	Problem,
	Question,
	Spinner,
} from "@bittery/ui";
import {
	IconCircleCheck,
	IconLaptop,
	IconMonitor,
	IconOffline,
	IconPencil,
	IconRefresh,
	IconSmartphone,
} from "@bittery/ui/icons";
import { useQueryClient } from "@tanstack/react-query";
import { useState } from "react";
import { AnotherDevice } from "../door/another-device";
import { useToast } from "../frame/messages";
import {
	type Device,
	lastUsed,
	nameOfDevice,
	othersInRow,
	softwareOf,
	sortDevices,
} from "./devices";
import { SettingRow, SettingText, settingStack } from "./setting-row";
import { useSettings } from "./settings-context";

/** Where somebody is signed in. */
export function DevicesSetting() {
	const { m } = useI18n();
	const read = useRuntimeDeviceSessions();
	const others =
		read.status === "ready"
			? sortDevices(read.data).filter((device) => !device.isCurrentSession)
			: null;
	return (
		<SettingRow
			id="devices"
			sign={<IconLaptop />}
			name={m.devices()}
			state={
				others === null
					? m.devices_what()
					: others.length === 0
						? m.devices_only_this()
						: m.devices_this_and({ devices: othersInRow(others) })
			}
		>
			<Devices />
		</SettingRow>
	);
}

function Devices() {
	const { m } = useI18n();
	const toast = useToast();
	const queryClient = useQueryClient();
	const read = useRuntimeDeviceSessions();
	// One owner for all rows, so a row that goes does not take its own command along.
	const commands = useRuntimeDeviceSessionCommands();
	const { open } = useSettings();
	const [doomed, setDoomed] = useState<Device | null>(null);
	const [signedOut, setSignedOut] = useState<string | null>(null);

	if (read.status === "offline" || read.status === "failed")
		return (
			<div className="pb-1">
				<Problem
					sign={<IconOffline />}
					title={m.devices_unknown()}
					actions={
						<Button
							onClick={() =>
								queryClient.invalidateQueries({
									queryKey: serverReadKey(DEVICE_SESSIONS_RESOURCE),
								})
							}
						>
							<IconRefresh />
							{m.outside_silent_retry()}
						</Button>
					}
				>
					{m.devices_unknown_text()}
				</Problem>
			</div>
		);
	if (read.status !== "ready")
		return (
			<p
				role="status"
				className="grid h-26 animate-late place-items-center text-ink-quiet"
			>
				<Spinner className="size-5" />
				<span className="sr-only">{m.devices_loading()}</span>
			</p>
		);

	const devices = sortDevices(read.data);
	const signOut = async (device: Device) => {
		try {
			const answer = await commands.revoke.mutateAsync({
				sessionId: device.id,
			});
			if (answer.type === "currentDeviceSessionRevokeRefused")
				return toast.error(m.device_is_this_one());
			const name = nameOfDevice(device);
			setSignedOut(name);
			announce(m.device_signed_out({ name }));
		} catch (error) {
			toast.error(errorText(error));
		} finally {
			setDoomed(null);
		}
	};
	return (
		<div className={settingStack}>
			<Lines aria-label={m.devices()}>
				{devices.map((device) => (
					<DeviceLine
						key={device.id}
						device={device}
						isBusy={commands.isPending(device.id)}
						onRename={async (deviceName) => {
							try {
								await commands.rename.mutateAsync({
									sessionId: device.id,
									deviceName,
								});
								return true;
							} catch (error) {
								toast.error(errorText(error));
								return false;
							}
						}}
						onSignOut={() => setDoomed(device)}
					/>
				))}
			</Lines>
			{signedOut !== null ? (
				<SignedOut name={signedOut} onChangePassword={() => open("password")} />
			) : devices.length > 1 ? (
				<SettingText className="mt-1">{m.devices_lost()}</SettingText>
			) : (
				<SettingText className="mt-1 flex items-center gap-2 [&_svg]:text-good">
					<IconCircleCheck />
					{m.devices_nowhere_else()}
				</SettingText>
			)}
			<AnotherDevice />
			<Question
				open={doomed !== null}
				onOpenChange={(isOpen) => !isOpen && setDoomed(null)}
				testId="sign-out-device-question"
				title={m.device_sign_out_question({
					name: doomed ? nameOfDevice(doomed) : "",
				})}
				description={m.device_sign_out_text()}
				cancelLabel={m.cancel()}
				confirmLabel={m.device_sign_out()}
				isDangerous
				staysOpen
				busy={
					doomed !== null &&
					commands.isPending(doomed.id) &&
					m.device_sign_out_busy()
				}
				onConfirm={() => doomed && void signOut(doomed)}
			/>
		</div>
	);
}

function DeviceLine({
	device,
	isBusy,
	onRename,
	onSignOut,
}: {
	device: Device;
	isBusy: boolean;
	/** Answers whether that worked. */
	onRename: (name: string) => Promise<boolean>;
	onSignOut: () => void;
}) {
	const { m } = useI18n();
	const [isNaming, setIsNaming] = useState(false);
	const name = nameOfDevice(device);
	const kind = `${device.platform} ${device.osName}`;
	const Sign = /mobile|ios|android/i.test(kind)
		? IconSmartphone
		: /windows|linux/i.test(kind)
			? IconMonitor
			: IconLaptop;
	const about = [
		device.isCurrentSession
			? m.device_this()
			: m.device_last({ when: lastUsed(device) }),
		softwareOf(device),
		device.ipAddress,
	]
		.filter(Boolean)
		.join(", ");
	return (
		<Line
			data-testid="device-row"
			data-device-id={device.id}
			data-device-current={device.isCurrentSession}
			picture={<Sign />}
			title={
				isNaming ? (
					<NameOfDevice
						name={device.deviceName ?? ""}
						isBusy={isBusy}
						onDone={async (next) => {
							if (next === null || next === name || (await onRename(next)))
								setIsNaming(false);
						}}
					/>
				) : (
					name
				)
			}
			detail={!isNaming && about}
			end={
				!isNaming && (
					<span className="flex shrink-0 items-center gap-1">
						<IconButton
							label={m.device_rename({ name })}
							onClick={() => setIsNaming(true)}
							data-testid="rename-device-button"
						>
							<IconPencil />
						</IconButton>
						{!device.isCurrentSession && (
							<Button
								onClick={onSignOut}
								aria-label={m.device_sign_out_named({ name })}
								data-testid="revoke-device-button"
							>
								{m.device_sign_out()}
							</Button>
						)}
					</span>
				)
			}
		/>
	);
}

/** Enter keeps the new name, Escape and leaving the field do not. */
function NameOfDevice({
	name,
	isBusy,
	onDone,
}: {
	name: string;
	isBusy: boolean;
	onDone: (name: string | null) => void;
}) {
	const { m } = useI18n();
	const [written, setWritten] = useState(name);
	return (
		<form
			className="-my-0.5 flex items-center gap-2"
			onSubmit={(event) => {
				event.preventDefault();
				onDone(written.trim() || null);
			}}
			onKeyDown={(event) => {
				if (event.key !== "Escape") return;
				event.stopPropagation();
				onDone(null);
			}}
		>
			<Input
				autoFocus
				aria-label={m.device_name()}
				maxLength={100}
				value={written}
				onValueChange={setWritten}
				onFocus={({ currentTarget }) => currentTarget.select()}
				data-testid="device-name-input"
			/>
			<Button onClick={() => onDone(null)}>{m.cancel()}</Button>
			<Button type="submit" variant="main" busy={isBusy && m.saving()}>
				{m.save()}
			</Button>
		</form>
	);
}

function SignedOut({
	name,
	onChangePassword,
}: {
	name: string;
	onChangePassword: () => void;
}) {
	const { m } = useI18n();
	return (
		<div
			role="status"
			data-testid="device-signed-out"
			className="-mx-inset mt-2 mb-2 grid grid-cols-[auto_minmax(0,1fr)_auto] items-center gap-3 rounded-in bg-well px-inset py-3.5 shadow-well phone:mx-0 phone:grid-cols-[auto_minmax(0,1fr)] phone:px-4 [&_b]:block [&_b]:font-strong"
		>
			<IconCircleCheck className="mt-0.5 size-4.5 self-start text-good" />
			<div className="text-pretty text-ink-soft text-small">
				<b className="text-ink text-row">{m.device_signed_out({ name })}</b>
				{m.device_signed_out_text()}
				<b className="mt-2 text-ink text-row">{m.device_was_open()}</b>
				{m.device_was_open_text()}
			</div>
			<Button
				onClick={onChangePassword}
				className="phone:col-span-full phone:h-11"
			>
				{m.password_change()}
			</Button>
		</div>
	);
}
