import {
	errorText,
	isCancelled,
	refusalText,
} from "@bittery/client-runtime/presentation";
import type { VaultRole } from "@bittery/client-runtime/protocol";
import { useRuntimeGiveAccess } from "@bittery/client-runtime/react";
import { useI18n } from "@bittery/i18n/react";
import { createContext, type ReactNode, useContext, useState } from "react";
import { useToast } from "../frame/messages";
import { TEAM_KEYS } from "../team/use-team";
import { firstNameOf, peopleWord } from "./people";

interface Gift {
	people: readonly { userId: string; name: string }[];
	vaults: readonly { vaultId: string; name: string; role: VaultRole }[];
}

interface GiveAccess {
	/** Every person gets every Vault, and the answer is said here. */
	give: (gift: Gift) => Promise<void>;
	isGiving: (userId: string) => boolean;
}

const GiveAccessContext = createContext<GiveAccess | null>(null);

export function useGiveAccess(): GiveAccess {
	const access = useContext(GiveAccessContext);
	if (!access) throw new Error("Giving access needs its provider.");
	return access;
}

/** Stands around the pages, because the place that asks is often gone before the answer is there. */
export function GiveAccessProvider({ children }: { children: ReactNode }) {
	const { m } = useI18n();
	const toast = useToast();
	const access = useRuntimeGiveAccess(TEAM_KEYS);
	const [giving, setGiving] = useState<readonly string[]>([]);

	const vaultWord = (vaults: Gift["vaults"]) =>
		vaults.length > 2
			? m.access_more_vaults({ count: vaults.length })
			: peopleWord(vaults.map(({ name }) => name));
	const give = async ({ people, vaults }: Gift) => {
		const userIds = people.map(({ userId }) => userId);
		setGiving((now) => [...now, ...userIds]);
		try {
			const results = await access.mutateAsync({
				userIds,
				vaults: [...vaults],
			});
			/** The people and Vaults of the pairs that went well, or of the others. */
			const among = (isGiven: boolean) => {
				const pairs = results.filter(
					({ refused }) => (refused === null) === isGiven,
				);
				const names = people
					.filter((each) => pairs.some(({ userId }) => userId === each.userId))
					.map(({ name }) => firstNameOf(name));
				return {
					isOne: names.length === 1,
					words: {
						people: peopleWord(names),
						vaults: vaultWord(
							vaults.filter((each) =>
								pairs.some(({ vaultId }) => vaultId === each.vaultId),
							),
						),
					},
				};
			};
			if (results.some(({ refused }) => refused === null)) {
				const { isOne, words } = among(true);
				toast(isOne ? m.access_given_one(words) : m.access_given(words));
			}
			const refused = results.find((pair) => pair.refused !== null)?.refused;
			if (refused) {
				const { isOne, words } = among(false);
				toast.error(
					isOne ? m.access_refused_one(words) : m.access_refused(words),
					{ description: refusalText(refused) },
				);
			}
		} catch (error) {
			if (!isCancelled(error)) toast.error(errorText(error));
		} finally {
			setGiving((now) => now.filter((userId) => !userIds.includes(userId)));
		}
	};
	return (
		<GiveAccessContext.Provider
			value={{ give, isGiving: (userId) => giving.includes(userId) }}
		>
			{children}
		</GiveAccessContext.Provider>
	);
}
