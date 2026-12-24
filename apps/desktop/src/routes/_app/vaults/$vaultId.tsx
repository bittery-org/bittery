import { VaultPage } from "@bittery/app";
import { createFileRoute } from "@tanstack/react-router";

export const Route = createFileRoute("/_app/vaults/$vaultId")({
	component: () => {
		const { vaultId } = Route.useParams();
		return <VaultPage key={vaultId} vaultId={vaultId} />;
	},
});
