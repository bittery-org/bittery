import type { NamedVaultAccess } from "@bittery/client-runtime/protocol";
import { useI18n } from "@bittery/i18n/react";
import {
	Button,
	Dialog,
	DialogContent,
	DialogFooter,
	DialogHeader,
	DialogTitle,
	Still,
} from "@bittery/ui";
import { useState } from "react";
import type { OpenInvitation } from "./use-team";
import { WishedVaults } from "./wished-vaults";

/** Changes what somebody gets who has not answered their Invitation yet. */
export function InvitationVaultsDialog({
	invitation,
	isSaving,
	onSave,
	onClose,
}: {
	invitation: OpenInvitation | null;
	isSaving: boolean;
	onSave: (invitation: OpenInvitation, vaults: NamedVaultAccess[]) => void;
	onClose: () => void;
}) {
	const { m } = useI18n();
	return (
		<Dialog
			open={invitation !== null}
			onOpenChange={(open) => !open && onClose()}
		>
			<DialogContent
				className="w-[min(36rem,100%-2rem)] [--form-label:6.25rem]"
				data-testid="invitation-vaults-dialog"
			>
				<DialogHeader>
					<DialogTitle>{m.invitation_vaults()}</DialogTitle>
				</DialogHeader>
				{invitation && (
					<Wishes
						invitation={invitation}
						isSaving={isSaving}
						onSave={onSave}
						onClose={onClose}
					/>
				)}
			</DialogContent>
		</Dialog>
	);
}

function Wishes({
	invitation,
	isSaving,
	onSave,
	onClose,
}: Omit<Parameters<typeof InvitationVaultsDialog>[0], "invitation"> & {
	invitation: OpenInvitation;
}) {
	const { m } = useI18n();
	const [vaults, setVaults] = useState(invitation.vaults);
	return (
		<div className="grid gap-2 phone:flex phone:flex-1 phone:flex-col phone:gap-2.5">
			<p className="mb-1 text-ink-soft [overflow-wrap:anywhere]">
				{invitation.email}
			</p>
			<Still isStill={isSaving}>
				<WishedVaults wishes={vaults} onChange={setVaults} />
			</Still>
			<DialogFooter className="mt-1 phone:mt-auto">
				<Button onClick={onClose} disabled={isSaving} className="phone:hidden">
					{m.cancel()}
				</Button>
				<Button
					variant="main"
					onClick={() => onSave(invitation, vaults)}
					busy={isSaving && m.form_saving()}
				>
					{m.save()}
				</Button>
			</DialogFooter>
		</div>
	);
}
