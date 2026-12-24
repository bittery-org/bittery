import {
	useCreateVault,
	useRuntimeClient,
	useRuntimeSession,
} from "@bittery/client-runtime/react";
import { useI18n } from "@bittery/i18n/react";
import { toast } from "@bittery/ui";
import { useNavigate } from "@tanstack/react-router";
import { finishVaultCreation } from "../runtime/vault-creation";
import {
	CreateVaultDialog,
	type CreateVaultFormValue,
} from "./create-vault-dialog";

/** Makes a Vault and goes there. */
export function NewVaultDialog({
	open,
	onOpenChange,
}: {
	open: boolean;
	onOpenChange: (open: boolean) => void;
}) {
	const { m } = useI18n();
	const runtime = useRuntimeClient();
	const session = useRuntimeSession();
	const navigate = useNavigate();
	const createVault = useCreateVault();
	const accounts = session.accounts.flatMap((account) =>
		account.access === "unlocked" && account.displayIdentity
			? [{ accountId: account.accountId, email: account.displayIdentity.email }]
			: [],
	);

	const create = async (data: CreateVaultFormValue) => {
		const { accountId } = data;
		const vault = await createVault.mutateAsync({
			accountId,
			name: data.name,
			vaultType: data.type === "team" ? "shared" : "personal",
			icon: data.icon,
		});
		void navigate({
			to: "/vaults/$vaultId",
			params: { vaultId: vault.vaultId },
		});
		void finishVaultCreation(
			runtime,
			{ accountId, ...vault },
			data.imageFile,
		).then((result) => {
			if (result === "rejected")
				toast.error(m.vaults_create_dialog_toast_create_failed());
			if (result === "withoutPicture")
				toast.error(m.vaults_create_dialog_toast_image_failed());
		});
	};

	return (
		<CreateVaultDialog
			open={open}
			onOpenChange={onOpenChange}
			onSubmit={create}
			accounts={accounts}
			defaultAccountId={session.accountId ?? ""}
		/>
	);
}
