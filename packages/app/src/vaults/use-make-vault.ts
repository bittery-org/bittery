import { RuntimeRequestError } from "@bittery/client-runtime/client";
import { errorText, isCancelled } from "@bittery/client-runtime/presentation";
import {
	useCreateVault,
	useRuntimeClient,
} from "@bittery/client-runtime/react";
import { useI18n } from "@bittery/i18n/react";
import type { SignColor } from "@bittery/ui";
import { useToast } from "../frame/messages";
import { useItems } from "../items/items-provider";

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
 * Makes a Vault and answers with its id, or with nothing if that did not work. Core has it at once, and
 * the Server may take longer.
 */
export function useMakeVault() {
	const { m } = useI18n();
	const toast = useToast();
	const runtime = useRuntimeClient();
	const { accountId } = useItems();
	const createVault = useCreateVault();
	return async (
		{ name, icon, color, shortForm, picture, isShared = false }: NewVault,
		/** Once it has its picture. */
		afterwards?: (vaultId: string) => void,
	): Promise<string | null> => {
		if (!accountId) return null;
		/** Core waits with both until the Server has the Vault. One that it refuses stands under "Not saved". */
		const finish = async (vaultId: string) => {
			try {
				if (picture)
					await runtime.setVaultImage({ accountId, vaultId, file: picture });
			} catch (error) {
				if (
					error instanceof RuntimeRequestError &&
					error.code === "NOT_APPLIED"
				)
					return;
				if (!isCancelled(error)) toast.error(m.vault_no_picture());
			}
			afterwards?.(vaultId);
		};
		try {
			const vault = await createVault.mutateAsync({
				accountId,
				name: name.trim(),
				icon: icon ?? (await runtime.suggestVaultIcon(name)),
				color,
				shortForm: shortForm || null,
				vaultType: isShared ? "shared" : "personal",
			});
			void finish(vault.vaultId);
			return vault.vaultId;
		} catch (error) {
			if (!isCancelled(error)) toast.error(errorText(error));
			return null;
		}
	};
}
