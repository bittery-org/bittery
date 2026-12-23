import {
	dashboardTeamCount,
	deriveDashboardStats,
} from "@bittery/client-runtime/presentation";
import {
	useRuntimeAccountIdentity,
	useRuntimeDeviceSessions,
	useRuntimeItemsView,
} from "@bittery/client-runtime/react";
import { Skeleton } from "@bittery/ui";
import {
	IconKey as Key,
	IconLaptop as Laptop,
	IconLock as Lock,
	IconUsers as Users,
} from "@bittery/ui/icons";
import { useI18n } from "@/providers/i18n-provider";

export function StatStrip() {
	const itemsView = useRuntimeItemsView();
	const stats = deriveDashboardStats(itemsView);
	// The Team comes from the display identity the Runtime already publishes: it holds offline.
	const identity = useRuntimeAccountIdentity();
	const devicesRead = useRuntimeDeviceSessions();
	const { m } = useI18n();
	const localLoading = itemsView.state === "loading";

	const cells = [
		{
			id: "vaults",
			label: m.dashboard_stats_card_vaults_title(),
			value: stats.vaultCount,
			loading: localLoading,
			icon: Lock,
		},
		{
			id: "items",
			label: m.dashboard_stats_card_items_title(),
			value: stats.itemCount,
			loading: localLoading,
			icon: Key,
		},
		{
			id: "teams",
			label: m.dashboard_stats_card_teams_title(),
			value: dashboardTeamCount(identity),
			loading: false,
			icon: Users,
		},
		{
			id: "devices",
			label: m.dashboard_home_devices_title(),
			// Sessions are online-only: offline shows no count rather than a wrong zero.
			value: devicesRead.status === "ready" ? devicesRead.data.length : "—",
			loading: devicesRead.status === "loading",
			icon: Laptop,
		},
	];

	return (
		<div className="grid grid-cols-2 rounded-lg border bg-card sm:grid-cols-4 sm:divide-x">
			{cells.map((cell) => (
				<div
					key={cell.id}
					className="flex items-center gap-3 px-4 py-3.5"
					data-testid={`stat-${cell.id}`}
				>
					<div className="inline-flex size-8 shrink-0 items-center justify-center rounded-md border bg-foreground/3 text-muted-foreground">
						<cell.icon className="size-4" />
					</div>
					<div className="min-w-0">
						<p className="font-semibold text-[10.5px] text-muted-foreground uppercase tracking-[0.06em]">
							{cell.label}
						</p>
						<div
							className="font-semibold text-lg tabular-nums leading-6"
							data-testid={`stat-${cell.id}-value`}
						>
							{cell.loading ? (
								<Skeleton className="mt-1 h-5 w-10" />
							) : (
								cell.value
							)}
						</div>
					</div>
				</div>
			))}
		</div>
	);
}
