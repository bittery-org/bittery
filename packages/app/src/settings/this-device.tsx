import { errorText } from "@bittery/client-runtime/presentation";
import { useRuntimeClient } from "@bittery/client-runtime/react";
import { useI18n } from "@bittery/i18n/react";
import { announce, Segmented, Switch } from "@bittery/ui";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { useTheme } from "next-themes";
import { useBiometrics, wayOf } from "../account/biometrics";
import { useToast } from "../frame/messages";
import { useItems } from "../items/items-provider";
import { SettingLine } from "./setting-line";

export function ColorsLine() {
	const { theme = "system", setTheme } = useTheme();
	return <ColorsChoice value={theme as Colors} onChange={setTheme} />;
}

type Colors = "light" | "dark" | "system";

/** The same for a host that keeps the choice itself. */
export function ColorsChoice({
	value,
	onChange,
}: {
	value: Colors;
	onChange: (value: Colors) => void;
}) {
	const { m } = useI18n();
	return (
		<SettingLine name={m.colors()}>
			<Segmented
				label={m.colors()}
				value={value}
				onChange={onChange}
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
export function LockLine({ noteForNever }: { noteForNever?: string }) {
	const { m } = useI18n();
	const toast = useToast();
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
			{current === NEVER && noteForNever && (
				<p className="basis-full text-ink-soft text-small">{noteForNever}</p>
			)}
		</SettingLine>
	);
}

/** The Server fetches them, so it knows the names of the websites. Not everybody wants that. */
export function WebsiteIconsLine() {
	const { m } = useI18n();
	const toast = useToast();
	const runtime = useRuntimeClient();
	const { accountId, hidesWebsiteIcons } = useItems();
	const change = useMutation({
		mutationFn: (isOn: boolean) =>
			runtime.setWebsiteIcons(accountId ?? "", isOn),
		onError: (error) => toast.error(errorText(error)),
	});
	return (
		<SettingLine name={m.website_icons()}>
			<Switch
				aria-label={m.website_icons()}
				checked={change.isPending ? change.variables : !hidesWebsiteIcons}
				onCheckedChange={(isOn) => change.mutate(isOn)}
				data-testid="website-icons"
			/>
		</SettingLine>
	);
}

const DAY = 24 * 60 * MINUTE;
const PERIODS = [14 * DAY, 30 * DAY, 60 * DAY, 90 * DAY];

/** Only where there is something that knows the finger or the face of the person. */
export function BiometricLines() {
	const { m } = useI18n();
	const toast = useToast();
	const runtime = useRuntimeClient();
	const queryClient = useQueryClient();
	const { accountId } = useItems();
	const { data } = useBiometrics();
	const change = useMutation({
		mutationFn: (enabled: boolean) =>
			runtime.setBiometricEnabled(accountId ?? "", enabled),
		onSuccess: (enabled) =>
			announce(
				enabled ? m.biometric_is_on({ way }) : m.biometric_is_off({ way }),
			),
		onError: (error) => toast.error(errorText(error)),
		onSettled: () =>
			queryClient.invalidateQueries({ queryKey: useBiometrics.key }),
	});
	if (!data?.hardware.hasHardware) return null;
	const way = wayOf(data.hardware, m);
	const own = data.accounts.find((account) => account.accountId === accountId);
	const isEnabled = change.isPending ? change.variables : own?.enabled === true;
	const name = m.biometric_unlock({ way });
	return (
		<>
			<SettingLine name={name}>
				{data.hardware.isEnrolled ? (
					<Switch
						aria-label={name}
						checked={isEnabled}
						onCheckedChange={(next) => change.mutate(next)}
						data-testid="biometric-switch"
					/>
				) : (
					<span className="text-pretty text-ink-quiet text-small">
						{m.biometric_not_set_up({ way })}
					</span>
				)}
			</SettingLine>
			{isEnabled && <ReentryLine />}
		</>
	);
}

/** Whoever only ever uses a finger forgets the master password. So it is asked for now and then. */
function ReentryLine() {
	const { m } = useI18n();
	const toast = useToast();
	const runtime = useRuntimeClient();
	const queryClient = useQueryClient();
	const { accountId } = useItems();
	const queryKey = ["master-password-reentry", accountId];
	const { data: current } = useQuery({
		queryKey,
		queryFn: () => runtime.masterPasswordReentryPeriod(accountId ?? ""),
		enabled: accountId !== null,
	});
	const change = useMutation({
		mutationFn: (period: number) =>
			runtime.setMasterPasswordReentryPeriod(period),
		onSuccess: (period) => queryClient.setQueryData(queryKey, period),
		onError: (error) => toast.error(errorText(error)),
	});
	return (
		<SettingLine name={m.reentry_after()}>
			<Segmented
				label={m.reentry_after()}
				value={(change.isPending ? change.variables : current) ?? 0}
				onChange={(period) => change.mutate(period)}
				options={PERIODS.map((value) => ({
					value,
					label: m.reentry_days({ count: value / DAY }),
				}))}
			/>
		</SettingLine>
	);
}
