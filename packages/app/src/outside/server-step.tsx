import { isServerClosed } from "@bittery/api-contract";
import { RuntimeRequestError } from "@bittery/client-runtime/client";
import { errorText } from "@bittery/client-runtime/presentation";
import { useRuntimeClient } from "@bittery/client-runtime/react";
import { useI18n } from "@bittery/i18n/react";
import {
	readServerAddress,
	wholeAddress,
} from "@bittery/shared/server-address";
import {
	InsecureTransportError,
	isRemoteHttpServer,
} from "@bittery/shared/server-transport-policy";
import { Button, Field, Input, Switch } from "@bittery/ui";
import { IconGlobe, IconLaptop } from "@bittery/ui/icons";
import { useRef, useState } from "react";
import { textInKitFile } from "../kit/read-kit";
import type { ConnectToServer, FoundServer } from "./account-server-provider";
import {
	OutsideForm,
	OutsidePage,
	PageHead,
	QuietLinks,
	quietLink,
} from "./outside-page";
import { useAttempt } from "./use-attempt";

/** Nothing is installed or contacted before the person chooses. */
export function ChooseServer({
	onStart,
	onRestore,
	onAddress,
	onBack,
}: {
	onRestore?: () => void;
	onStart: () => Promise<void>;
	onAddress: () => void;
	onBack?: () => void;
}) {
	const { m } = useI18n();
	const starting = useAttempt();
	const [failed, setFailed] = useState(false);
	return (
		<OutsidePage>
			<PageHead title={m.desktop_setup_title()} hasFocus>
				{m.desktop_setup_text()}
			</PageHead>
			<div className="grid gap-3">
				<Button
					size="wide"
					variant="main"
					busy={starting.isRunning && m.desktop_setup_busy()}
					onClick={() =>
						starting.run(async () => {
							setFailed(false);
							await onStart().catch(() => setFailed(true));
						})
					}
				>
					<IconLaptop />
					{m.desktop_on_this_computer()}
				</Button>
				{failed && (
					<p role="alert" className="text-danger-ink text-small">
						{m.desktop_setup_failed()}
					</p>
				)}
				<Button size="wide" disabled={starting.isRunning} onClick={onAddress}>
					<IconGlobe />
					{m.desktop_existing_server()}
				</Button>
				{onRestore && (
					<Button
						variant="quiet"
						size="wide"
						disabled={starting.isRunning}
						onClick={onRestore}
					>
						{m.backup_restore()}
					</Button>
				)}
			</div>
			{onBack && (
				<QuietLinks>
					<button
						type="button"
						className={quietLink}
						disabled={starting.isRunning}
						onClick={onBack}
					>
						{m.ui_back()}
					</button>
				</QuietLinks>
			)}
		</OutsidePage>
	);
}

/** Connect to an existing Server with its whole address. */
export function ServerStep({
	address,
	onAddressChange,
	connect,
	isClosed = false,
	onFound,
	onBack,
}: {
	address: string;
	onAddressChange: (address: string) => void;
	connect: ConnectToServer;
	/** The address that this Device knows does not open the Server any more. */
	isClosed?: boolean;
	onFound: (server: FoundServer) => void;
	onBack?: () => void;
}) {
	const { m } = useI18n();
	const runtime = useRuntimeClient();
	const kitFile = useRef<HTMLInputElement>(null);
	const next = useRef<HTMLButtonElement>(null);
	const search = useAttempt();
	const [error, setError] = useState<string | undefined>(
		isClosed ? m.closed_refused() : undefined,
	);
	const [allowsHttp, setAllowsHttp] = useState(false);
	const [newKey, setNewKey] = useState<string>();
	const [confirmed, setConfirmed] = useState(false);
	const typed = readServerAddress(address);
	const needsKey = newKey === address;
	const needsConsent = typed !== null && isRemoteHttpServer(typed.url);

	const write = (next: string) => {
		setError(undefined);
		// Whoever said yes meant the address that stood there.
		setAllowsHttp(false);
		setNewKey(undefined);
		setConfirmed(false);
		onAddressChange(next);
	};
	/** The kit has the whole address. Its keys come later, and nothing of them is kept here. */
	const readFromKit = async (file: File) => {
		const text = await textInKitFile(file).catch(() => null);
		const kit =
			text && (await runtime.readEmergencyKit(text).catch(() => null));
		if (!kit) return setError(m.kit_read_no_kit());
		write(kit.serverUrl);
		next.current?.focus();
	};

	const look = () =>
		search.run(async () => {
			if (typed === null) return setError(m.server_step_nobody());
			const target = wholeAddress(typed.url, typed.secret, typed.pin);
			if (typed.pin) {
				if (needsKey && !confirmed) return;
				try {
					const answer = needsKey
						? await runtime.confirmServerKey(target)
						: await runtime.findServer({
								address: target,
								insecureTransportConfirmed: false,
							});
					if (answer.type === "keyChanged") {
						setConfirmed(false);
						return setNewKey(address);
					}
					if (answer.type === "found")
						return onFound(connect(answer.serverUrl, false));
					return setError(
						answer.type === "closed"
							? m.closed_refused()
							: m.server_step_nobody(),
					);
				} catch (cause) {
					return setError(errorText(cause));
				}
			}
			const server = connect(target, allowsHttp);
			try {
				// Everybody may ask this, so it says whether a Bittery is there. The next one opens only
				// with the whole address.
				await server.api.meta.get();
				await server.api.auth.registrationStatus();
			} catch (cause) {
				if (cause instanceof RuntimeRequestError)
					return setError(errorText(cause));
				if (isServerClosed(cause))
					return setError(
						typed.secret !== null
							? m.closed_refused()
							: typed.hasSecondPart
								? m.closed_cut_off()
								: m.closed_part_missing(),
					);
				return setError(
					cause instanceof InsecureTransportError &&
						cause.reason === "OPERATOR_DISABLED"
						? m.server_step_https_only()
						: m.server_step_nobody(),
				);
			}
			onFound(server);
		});

	return (
		<OutsidePage>
			<PageHead title={m.server_step_title()} step={[1, 4]}>
				{m.server_step_text()}
			</PageHead>
			<OutsideForm onSubmit={look} testId="server-form">
				<Field label={m.server_step_address()} error={error} isTall>
					<Input
						id="server"
						type={address.includes("#") ? "password" : "text"}
						autoComplete="off"
						spellCheck={false}
						autoFocus
						inputMode="url"
						autoCapitalize="off"
						placeholder={m.server_step_placeholder()}
						value={address}
						disabled={search.isRunning}
						onValueChange={write}
					/>
				</Field>
				{(needsConsent || needsKey) && (
					// biome-ignore lint/a11y/noLabelWithoutControl: the switch inside is one
					<label className="flex cursor-pointer items-start gap-3 rounded-in bg-quiet px-4 py-3">
						<span className="flex-1">
							<b className="block font-medium">
								{needsKey
									? m.server_confirm_key()
									: m.auth_insecure_http_confirmation_label()}
							</b>
							<span className="text-pretty text-ink-soft text-small">
								{needsKey
									? m.server_confirm_key_text()
									: m.auth_insecure_http_confirmation_description()}
							</span>
						</span>
						<Switch
							checked={needsKey ? confirmed : allowsHttp}
							onCheckedChange={needsKey ? setConfirmed : setAllowsHttp}
							className="mt-0.5"
						/>
					</label>
				)}
				<Button
					ref={next}
					type="submit"
					variant="main"
					size="wide"
					busy={search.isRunning && m.server_step_busy()}
					disabled={(needsConsent && !allowsHttp) || (needsKey && !confirmed)}
				>
					{m.outside_continue()}
				</Button>
			</OutsideForm>
			<QuietLinks>
				<button
					type="button"
					onClick={() => kitFile.current?.click()}
					className={quietLink}
				>
					{m.server_step_from_kit()}
				</button>
				{onBack && (
					<button type="button" onClick={onBack} className={quietLink}>
						{m.ui_back()}
					</button>
				)}
			</QuietLinks>
			<input
				ref={kitFile}
				type="file"
				accept=".pdf,.txt,application/pdf,text/plain"
				hidden
				data-testid="kit-file"
				onChange={({ currentTarget }) => {
					const file = currentTarget.files?.[0];
					currentTarget.value = "";
					if (file) void readFromKit(file);
				}}
			/>
		</OutsidePage>
	);
}
