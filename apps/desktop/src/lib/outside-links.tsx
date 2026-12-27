import {
	isLocalServer,
	SettingForm,
	SettingRow,
	SettingText,
} from "@bittery/app";
import { useRuntimeAccountIdentity } from "@bittery/client-runtime/react";
import { useI18n } from "@bittery/i18n/react";
import {
	announce,
	Button,
	Field,
	Input,
	Still,
	SwitchField,
} from "@bittery/ui";
import { IconLink } from "@bittery/ui/icons";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { useState } from "react";
import type { OutsideLinks } from "../generated/tauri-commands";
import { outsideLinks, setOutsideLinks } from "./native";

const queryKey = ["outside-links"];

export function OutsideLinksSetting() {
	const me = useRuntimeAccountIdentity();
	return me && isLocalServer(me.serverUrl) ? <LocalSetting /> : null;
}

function LocalSetting() {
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
				<Form key={data.url} setting={data} />
			) : isError ? (
				<Button onClick={() => void refetch()}>{m.door_check_again()}</Button>
			) : (
				<SettingText>{state}</SettingText>
			)}
		</SettingRow>
	);
}

function Form({ setting }: { setting: OutsideLinks }) {
	const { m } = useI18n();
	const [url, setUrl] = useState(setting.url ?? "");
	const client = useQueryClient();
	const change = useMutation({
		mutationFn: setOutsideLinks,
		onSuccess: (_, { url }) =>
			announce(url ? m.outside_links_on({ url }) : m.outside_links_off()),
		onSettled: () => client.invalidateQueries({ queryKey }),
	});
	const turn = (on: boolean) => {
		if (change.isPending || (on && !url.trim())) return;
		change.mutate({ url: on ? url.trim() : null });
	};
	return (
		<SettingForm
			onSubmit={() => {}}
			lost={
				url !== (setting.url ?? "") && !change.isSuccess && m.outside_links()
			}
		>
			<SettingText>{m.outside_links_reachable()}</SettingText>
			<SettingText>{m.outside_links_proxy()}</SettingText>
			<SettingText>{m.outside_links_existing()}</SettingText>
			<Still isStill={change.isPending}>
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
							change.reset();
						}}
					/>
				</Field>
				<SwitchField
					label={m.outside_links()}
					note={m.outside_links_mail()}
					checked={setting.listening}
					disabled={!url.trim()}
					onCheckedChange={turn}
				/>
				{!setting.listening && setting.url && (
					<Button onClick={() => turn(false)}>
						{m.outside_links_forget()}
					</Button>
				)}
			</Still>
			{(change.isError || (setting.url && !setting.listening)) && (
				<p className="text-danger-ink" role="alert">
					{m.outside_links_problem()}
				</p>
			)}
		</SettingForm>
	);
}
