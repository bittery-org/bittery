import { SettingLine } from "@bittery/app";
import { useI18n } from "@bittery/i18n/react";
import { announce, Switch, toast } from "@bittery/ui";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { useTheme } from "next-themes";
import { useEffect } from "react";
import type { TellBrowsersArgs } from "../generated/tauri-commands";
import { browsersConnected, connectBrowsers, tellBrowsers } from "./native";

/** The browser extension looks like the app, and may ask for a finger in the language of the app. */
export function TellBrowsers() {
	const { m } = useI18n();
	const { theme = "system" } = useTheme();
	const promptMessage = m.unlock_biometric_prompt();
	useEffect(() => {
		const colors = theme as TellBrowsersArgs["colors"];
		void tellBrowsers({ colors, promptMessage });
	}, [theme, promptMessage]);
	return null;
}

const queryKey = ["browsers-connected"];

export function BrowsersLine() {
	const { m } = useI18n();
	const queryClient = useQueryClient();
	const { data: link } = useQuery({ queryKey, queryFn: browsersConnected });
	const change = useMutation({
		mutationFn: (isOn: boolean) => connectBrowsers({ isOn }),
		onSuccess: (_, isOn) =>
			announce(isOn ? m.browsers_are_on() : m.browsers_are_off()),
		onError: () => toast.error(m.browsers_failed()),
		onSettled: () => queryClient.invalidateQueries({ queryKey }),
	});
	return (
		<SettingLine name={m.browsers_connect()}>
			{link === "notInstalled" ? (
				<span className="text-pretty text-ink-quiet text-small">
					{m.browsers_not_installed()}
				</span>
			) : (
				<Switch
					aria-label={m.browsers_connect()}
					checked={change.isPending ? change.variables : link === "on"}
					disabled={link === undefined}
					onCheckedChange={(next) => change.mutate(next)}
				/>
			)}
		</SettingLine>
	);
}
