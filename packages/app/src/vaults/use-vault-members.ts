import {
	errorText,
	isCancelled,
	type RuntimeVaultOption,
} from "@bittery/client-runtime/presentation";
import { useRuntimeClient } from "@bittery/client-runtime/react";
import { useI18n } from "@bittery/i18n/react";
import { toast } from "@bittery/ui";
import { useQuery, useQueryClient } from "@tanstack/react-query";
import { useState } from "react";
import { useRecipientKeyVerification } from "./recipient-key-verification-provider";

/** Whoever is missing in a Vault: `["runtime", "availableVaultMembers", accountId, vaultId]`. */
export const VAULT_MEMBER_KEYS = [["runtime", "availableVaultMembers"]];

type VaultAddress = Pick<RuntimeVaultOption, "accountId" | "id">;

/** Who is in the Team and not in this Vault. */
export function useMissingMembers(
	{ accountId, id: vaultId }: VaultAddress,
	isAsked: boolean,
) {
	const runtime = useRuntimeClient();
	return useQuery({
		queryKey: ["runtime", "availableVaultMembers", accountId, vaultId],
		queryFn: ({ signal }) =>
			runtime.listAvailableVaultMembers({ accountId, vaultId }, { signal }),
		enabled: isAsked,
		// Somebody may have joined the Team since the list was open last.
		refetchOnMount: "always",
	});
}

/** Gives a Vault to people, one after the other. */
export function useAddMembers() {
	const { m } = useI18n();
	const runtime = useRuntimeClient();
	const queryClient = useQueryClient();
	const verification = useRecipientKeyVerification();
	const [adding, setAdding] = useState<readonly string[]>([]);

	const addOne = async (
		{ accountId, id: vaultId }: VaultAddress,
		person: { userId: string; publicKey: string; name: string; email: string },
	) =>
		verification.run(async (gesture) => {
			await gesture.approvedKey({
				recipientUserId: person.userId,
				publicKey: person.publicKey,
				label: person.email,
			});
			await gesture.checkActive();
			return runtime.addVaultMember(
				{ accountId, vaultId, userId: person.userId, role: "member" },
				{ signal: gesture.signal },
			);
		});

	const add = async (
		vault: VaultAddress & { name: string },
		userIds: readonly string[],
	) => {
		const { accountId, id: vaultId } = vault;
		setAdding(userIds);
		try {
			const missing = await runtime.listAvailableVaultMembers({
				accountId,
				vaultId,
			});
			for (const person of missing) {
				if (!userIds.includes(person.userId)) continue;
				const name = person.name.split(" ")[0] ?? person.name;
				try {
					const answer = await addOne(vault, person);
					if (answer.type === "vaultMemberAddUncertain")
						toast.warning(m.members_add_uncertain({ name }));
					else toast(m.members_added({ name, vault: vault.name }));
				} catch (error) {
					if (!isCancelled(error)) toast.error(errorText(error));
					else toast(m.members_not_yet({ name, vault: vault.name }));
				}
				await Promise.all(
					VAULT_MEMBER_KEYS.map((queryKey) =>
						queryClient.invalidateQueries({ queryKey }),
					),
				);
			}
		} catch (error) {
			if (!isCancelled(error)) toast.error(errorText(error));
		} finally {
			setAdding([]);
		}
	};
	return { add, isAdding: (userId: string) => adding.includes(userId) };
}
