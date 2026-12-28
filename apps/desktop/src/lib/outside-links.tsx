import {
	isLocalServer,
	SettingForm,
	SettingRow,
	SettingText,
	useAttempt,
} from "@bittery/app";
import {
	useRuntimeAccountIdentity,
	useRuntimeSession,
} from "@bittery/client-runtime/react";
import { useI18n } from "@bittery/i18n/react";
import {
	announce,
	Button,
	Field,
	Input,
	SecretInput,
	Still,
	SwitchField,
} from "@bittery/ui";
import { IconLink } from "@bittery/ui/icons";
import { useQuery, useQueryClient } from "@tanstack/react-query";
import { useState } from "react";
import type { OutsideLinks } from "../generated/tauri-commands";
import { outsideLinks, setOutsideLinks } from "./native";

const queryKey = ["outside-links"];

export function OutsideLinksSetting() {
	const me = useRuntimeAccountIdentity();
	const { accountId } = useRuntimeSession();
	return accountId && me && isLocalServer(me.serverUrl) ? (
		<LocalSetting key={accountId} accountId={accountId} />
	) : null;
}

function LocalSetting({ accountId }: { accountId: string }) {
	const { m } = useI18n();
	const { data, isError, refetch } = useQuery({
		queryKey,
		queryFn: outsideLinks,
		gcTime: 0,
		refetchOnMount: "always",
	});
	const state = data?.listening
		? m.outside_links_on({ url: data.url ?? "" })
		: data === null || data?.url || isError
			? m.outside_links_failed()
			: data
				? m.outside_links_off()
				: m.door_checking();
	return (
		<SettingRow
			id="outside-links"
			sign={<IconLink />}
			name={m.outside_links()}
			state={state}
		>
			{data !== undefined ? (
				<Form key={data?.url} accountId={accountId} setting={data} />
			) : isError ? (
				<Button onClick={() => void refetch()}>{m.door_check_again()}</Button>
			) : (
				<SettingText>{state}</SettingText>
			)}
		</SettingRow>
	);
}

function Form({
	setting,
	accountId,
}: {
	setting: OutsideLinks | null;
	accountId: string;
}) {
	const { m } = useI18n();
	const [url, setUrl] = useState(setting?.url ?? "");
	const client = useQueryClient();
	const [password, setPassword] = useState("");
	const attempt = useAttempt();
	const [problem, setProblem] = useState<string | null>(null);
	const canTurnOn = url.trim() && password;
	const turn = (on: boolean) =>
		attempt.run(async () => {
			if (on && !canTurnOn) return;
			setProblem(null);
			// Keep the proof out of the query and mutation caches.
			setPassword("");
			try {
				await setOutsideLinks({
					accountId,
					url: on ? url.trim() : null,
					masterPassword: on ? password : null,
				});
				announce(
					on ? m.outside_links_on({ url: url.trim() }) : m.outside_links_off(),
				);
			} catch (error) {
				setProblem(
					error === "denied"
						? m.outside_links_denied()
						: error === "not-saved"
							? m.outside_links_off_failed()
							: m.outside_links_problem(),
				);
			} finally {
				await client.invalidateQueries({ queryKey });
			}
		});
	const remove = (
		<Button onClick={() => turn(false)}>{m.outside_links_forget()}</Button>
	);
	if (!setting)
		return (
			<SettingForm onSubmit={() => {}}>
				<p className="text-danger-ink" role="alert">
					{problem ?? m.outside_links_unreadable()}
				</p>
				<Still isStill={attempt.isRunning}>{remove}</Still>
			</SettingForm>
		);
	return (
		<SettingForm
			onSubmit={() => {}}
			lost={url !== (setting.url ?? "") && m.outside_links()}
		>
			<SettingText>{m.outside_links_reachable()}</SettingText>
			<SettingText>{m.outside_links_proxy()}</SettingText>
			<SettingText>{m.outside_links_existing()}</SettingText>
			<Still isStill={attempt.isRunning}>
				<Field label={m.outside_links_address()}>
					<Input
						type="url"
						autoCapitalize="off"
						autoComplete="off"
						spellCheck={false}
						placeholder="https://share.example.com"
						value={url}
						readOnly={setting.listening}
						onValueChange={(value) => {
							setUrl(value);
							setProblem(null);
						}}
					/>
				</Field>
				{!setting.listening && (
					<Field label={m.master_password()} hint={m.outside_links_confirm()}>
						<SecretInput
							autoComplete="current-password"
							value={password}
							onValueChange={setPassword}
						/>
					</Field>
				)}
				<SwitchField
					label={m.outside_links()}
					note={m.outside_links_mail()}
					checked={setting.listening}
					disabled={!setting.listening && !canTurnOn}
					onCheckedChange={(on) => void turn(on)}
				/>
				{!setting.listening && setting.url && remove}
			</Still>
			{(problem || (setting.url && !setting.listening)) && (
				<p className="text-danger-ink" role="alert">
					{problem ?? m.outside_links_problem()}
				</p>
			)}
		</SettingForm>
	);
}
