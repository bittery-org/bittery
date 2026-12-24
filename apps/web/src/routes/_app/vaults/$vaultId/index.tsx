import { VaultPage } from "@bittery/app";
import { m } from "@bittery/i18n/paraglide/messages";
import { createFileRoute } from "@tanstack/react-router";

export const Route = createFileRoute("/_app/vaults/$vaultId/")({
	component: () => {
		const { vaultId } = Route.useParams();
		return <VaultPage key={vaultId} vaultId={vaultId} />;
	},
	head: () => ({ meta: [{ title: m.vaults_detail_meta_title() }] }),
});
