import { errorText } from "@bittery/client-runtime/presentation";
import {
	useRuntimeClient,
	useRuntimeSession,
} from "@bittery/client-runtime/react";
import {
	Select,
	SelectContent,
	SelectItem,
	SelectTrigger,
	SelectValue,
	toast,
} from "@bittery/ui";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { useI18n } from "@/providers/i18n-provider";

/** Milliseconds, and -1 for never. */
const AUTO_LOCK_OPTIONS = [
	{ value: "60000", unit: "minute" },
	{ value: "300000", unit: "minute" },
	{ value: "600000", unit: "minute" },
	{ value: "900000", unit: "minute" },
	{ value: "1800000", unit: "minute" },
	{ value: "3600000", unit: "hour" },
	{ value: "-1", unit: "never" },
] as const;

export function AutoLockSettings() {
	const { m } = useI18n();
	const client = useRuntimeClient();
	const queryClient = useQueryClient();
	const { accountId } = useRuntimeSession();
	const queryKey = ["auto-lock-timeout", accountId];
	const timeout = useQuery({
		queryKey,
		queryFn: () => client.inactivityTimeout(accountId ?? ""),
		enabled: accountId !== null,
	});
	const change = useMutation({
		mutationFn: (timeoutMs: number) =>
			client.setInactivityTimeout(accountId ?? "", timeoutMs),
		onSuccess: (timeoutMs) => {
			queryClient.setQueryData(queryKey, timeoutMs);
			toast.success(m.settings_auto_lock_toast_updated());
		},
		onError: (error) => toast.error(errorText(error)),
	});

	const getOptionLabel = (option: (typeof AUTO_LOCK_OPTIONS)[number]) => {
		if (option.unit === "never") {
			return m.settings_auto_lock_option_never();
		}
		const count =
			option.unit === "hour"
				? Number(option.value) / 3_600_000
				: Number(option.value) / 60_000;
		if (option.unit === "hour") {
			return count === 1
				? m.settings_auto_lock_option_hours_single({ count })
				: m.settings_auto_lock_option_hours_plural({ count });
		}
		return count === 1
			? m.settings_auto_lock_option_minutes_single({ count })
			: m.settings_auto_lock_option_minutes_plural({ count });
	};

	const options = AUTO_LOCK_OPTIONS.map((option) => ({
		value: option.value,
		label: getOptionLabel(option),
	}));

	return (
		<Select
			items={options}
			value={timeout.data === undefined ? null : String(timeout.data)}
			onValueChange={(value) => change.mutate(Number(value))}
			disabled={timeout.data === undefined || change.isPending}
		>
			<SelectTrigger className="w-full sm:w-45">
				<SelectValue />
			</SelectTrigger>
			<SelectContent>
				{options.map((option) => (
					<SelectItem key={option.value} value={option.value}>
						{option.label}
					</SelectItem>
				))}
			</SelectContent>
		</Select>
	);
}
