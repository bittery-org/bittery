import { errorText, isCancelled } from "@bittery/client-runtime/presentation";
import {
	useCreateVault,
	useRuntimeClient,
} from "@bittery/client-runtime/react";
import { useI18n } from "@bittery/i18n/react";
import { type SignColor, toast } from "@bittery/ui";
import { useItems } from "../items/items-provider";
import { finishVaultCreation } from "../runtime/vault-creation";
import { iconFor } from "./vault-icons";

export interface NewVault {
	name: string;
	icon?: string;
	/** Without a choice Core takes the one that is used least. */
	color?: SignColor;
	shortForm?: string;
	picture?: File;
	isShared?: boolean;
}

/**
 * Makes a Vault and answers with its id, or with nothing if that did not work. Core has it at once. The
 * Server may take longer, and what it does not accept is said when it answers.
 */
export function useMakeVault() {
	const { m } = useI18n();
	const runtime = useRuntimeClient();
	const { accountId } = useItems();
	const createVault = useCreateVault();
	return async (
		{ name, icon, color, shortForm, picture, isShared = false }: NewVault,
		/** For what needs the Server to know the Vault. */
		onArrived?: (vaultId: string) => void,
	): Promise<string | null> => {
		if (!accountId) return null;
		try {
			const vault = await createVault.mutateAsync({
				accountId,
				name: name.trim(),
				icon: icon ?? iconFor(name),
				color,
				shortForm: shortForm || null,
				vaultType: isShared ? "shared" : "personal",
			});
			void finishVaultCreation(runtime, { accountId, ...vault }, picture).then(
				(result) => {
					if (result === "rejected") return toast.error(m.vault_not_made());
					if (result === "withoutPicture") toast.error(m.vault_no_picture());
					onArrived?.(vault.vaultId);
				},
			);
			return vault.vaultId;
		} catch (error) {
			if (!isCancelled(error)) toast.error(errorText(error));
			return null;
		}
	};
}
