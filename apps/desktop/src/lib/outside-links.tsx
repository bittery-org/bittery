import {
	isLocalServer,
	SettingForm,
	SettingRow,
	SettingText,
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
	});
	const state = data?.listening
		? m.outside_links_on({ url: data.url ?? "" })
		: data?.url || isError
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
			{data ? (
				<Form key={data.url} accountId={accountId} setting={data} />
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
	setting: OutsideLinks;
	accountId: string;
}) {
	const { m } = useI18n();
	const [url, setUrl] = useState(setting.url ?? "");
	const client = useQueryClient();
	const [password, setPassword] = useState("");
	const [pending, setPending] = useState(false);
	const [problem, setProblem] = useState<string | null>(null);
	const canTurnOn = url.trim() && password;
	const turn = async (on: boolean) => {
		if (pending || (on && !canTurnOn)) return;
		setPending(true);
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
					: m.outside_links_problem(),
			);
		} finally {
			await client.invalidateQueries({ queryKey });
			setPending(false);
		}
	};
	return (
		<SettingForm
			onSubmit={() => {}}
			lost={url !== (setting.url ?? "") && m.outside_links()}
		>
			<SettingText>{m.outside_links_reachable()}</SettingText>
			<SettingText>{m.outside_links_proxy()}</SettingText>
			<SettingText>{m.outside_links_existing()}</SettingText>
			<Still isStill={pending}>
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
				{!setting.listening && setting.url && (
					<Button onClick={() => turn(false)}>
						{m.outside_links_forget()}
					</Button>
				)}
			</Still>
			{(problem || (setting.url && !setting.listening)) && (
				<p className="text-danger-ink" role="alert">
					{problem ?? m.outside_links_problem()}
				</p>
			)}
		</SettingForm>
	);
}
