import { deriveDashboardVaults } from "@bittery/client-runtime/presentation";
import { useRuntimeItemsView } from "@bittery/client-runtime/react";
import { Badge, Button, Skeleton, VaultAvatar } from "@bittery/ui";
import { Link } from "@tanstack/react-router";
import { useI18n } from "@/providers/i18n-provider";

export function VaultsCard() {
	// The local Replica answers, so the Vaults and their counts hold offline.
	const itemsView = useRuntimeItemsView();
	const vaults = deriveDashboardVaults(itemsView);
	const { m } = useI18n();

	return (
		<section
			className="rounded-lg border bg-card"
			data-testid="dashboard-vaults"
		>
			<div className="flex items-center gap-3 border-b p-4">
				<h2 className="min-w-0 flex-1 font-medium text-sm">
					{m.dashboard_stats_card_vaults_title()}
				</h2>
				<Button variant="ghost" size="sm" asChild>
					<Link to="/vaults">{m.dashboard_home_view_all()}</Link>
				</Button>
			</div>
			{itemsView.state === "loading" ? (
				<div className="space-y-2 px-4 py-3">
					<Skeleton className="h-4 w-40" />
					<Skeleton className="h-4 w-32" />
				</div>
			) : vaults.length > 0 ? (
				<div className="divide-y">
					{vaults.slice(0, 5).map(({ vault, itemCount }) => (
						<Link
							key={vault.id}
							to="/vaults/$vaultId"
							params={{ vaultId: vault.id }}
							search={{}}
							className="flex items-center gap-3 px-4 py-2.5 transition-colors hover:bg-foreground/4"
							data-testid="dashboard-vault"
							data-vault-id={vault.id}
						>
							<VaultAvatar
								name={vault.name}
								icon={vault.icon}
								imageUrl={vault.imageUrl}
								size="sm"
							/>
							<div className="min-w-0 flex-1">
								<p className="truncate font-medium text-sm">{vault.name}</p>
								<p className="mt-0.5 text-muted-foreground text-xs">
									{itemCount === 1
										? m.dashboard_home_items_count_single({ count: 1 })
										: m.dashboard_home_items_count_plural({
												count: itemCount,
											})}
								</p>
							</div>
							<Badge
								variant="outline"
								className="shrink-0 text-[10px] text-muted-foreground"
							>
								{vault.role}
							</Badge>
						</Link>
					))}
				</div>
			) : (
				<p className="px-4 py-3 text-muted-foreground text-sm">
					{m.dashboard_home_vaults_empty()}
				</p>
			)}
		</section>
	);
}
