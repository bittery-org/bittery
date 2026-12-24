import { errorText } from "@bittery/client-runtime/presentation";
import { useRuntimeClient } from "@bittery/client-runtime/react";
import { useI18n } from "@bittery/i18n/react";
import { announce, Segmented, toast } from "@bittery/ui";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { useTheme } from "next-themes";
import { useItems } from "../items/items-provider";
import { SettingLine } from "./setting-row";

export function ColorsLine() {
	const { m } = useI18n();
	const { theme = "system", setTheme } = useTheme();
	return (
		<SettingLine name={m.colors()}>
			<Segmented
				label={m.colors()}
				value={theme}
				onChange={setTheme}
				options={[
					{ value: "light", label: m.colors_light() },
					{ value: "dark", label: m.colors_dark() },
					{ value: "system", label: m.colors_system() },
				]}
			/>
		</SettingLine>
	);
}

export function LanguageLine() {
	const { m, locale, setLocale } = useI18n();
	return (
		<SettingLine name={m.language()}>
			<Segmented
				label={m.language()}
				value={locale}
				onChange={setLocale}
				options={[
					{ value: "de", label: <span lang="de">Deutsch</span> },
					{ value: "en", label: <span lang="en">English</span> },
				]}
			/>
		</SettingLine>
	);
}

const MINUTE = 60_000;
const NEVER = -1;
const TIMES = [5 * MINUTE, 10 * MINUTE, 30 * MINUTE, 60 * MINUTE, NEVER];

/** After how long without a key or a click Bittery locks itself on this Device. */
export function LockLine() {
	const { m } = useI18n();
	const runtime = useRuntimeClient();
	const queryClient = useQueryClient();
	const { accountId } = useItems();
	const queryKey = ["inactivity-timeout", accountId];
	const { data: current } = useQuery({
		queryKey,
		queryFn: () => runtime.inactivityTimeout(accountId ?? ""),
		enabled: accountId !== null,
	});
	const change = useMutation({
		mutationFn: (time: number) =>
			runtime.setInactivityTimeout(accountId ?? "", time),
		onSuccess: (time) => {
			queryClient.setQueryData(queryKey, time);
			announce(
				time === NEVER
					? m.lock_after_never()
					: m.lock_after_time({ time: word(time) }),
			);
		},
		onError: (error) => toast.error(errorText(error)),
	});
	const word = (time: number) =>
		time === NEVER
			? m.lock_never()
			: time < 60 * MINUTE
				? m.lock_minutes({ count: time / MINUTE })
				: m.lock_hours({ count: time / (60 * MINUTE) });
	// Whatever was chosen before stands among the others.
	const times =
		current === undefined || TIMES.includes(current)
			? TIMES
			: [...TIMES.filter((time) => time !== NEVER), current]
					.sort((a, b) => a - b)
					.concat(NEVER);
	return (
		<SettingLine name={m.lock_by_itself()}>
			<Segmented
				label={m.lock_after()}
				value={(change.isPending ? change.variables : current) ?? 0}
				onChange={(time) => change.mutate(time)}
				options={times.map((value) => ({ value, label: word(value) }))}
			/>
		</SettingLine>
	);
}
