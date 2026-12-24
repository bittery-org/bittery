import { useI18n } from "@bittery/i18n/react";
import { toast } from "@bittery/ui";
import { useEffect, useRef } from "react";
import { useItems } from "../items/items-provider";
import { peopleWord } from "./people";

/** Says when somebody has given this person a Vault, on whatever page they are. */
export function useArrivedVaults() {
	const { m } = useI18n();
	const { state, vaults } = useItems();
	/** Every Vault since the app was opened, so that one that was only hidden for a while is not new. */
	const known = useRef<Set<string> | null>(null);
	useEffect(() => {
		if (state !== "ready") return;
		const before = known.current;
		known.current = new Set([...(before ?? []), ...vaults.map(({ id }) => id)]);
		if (!before) return;
		const names = vaults
			.filter(({ id, role }) => role !== "owner" && !before.has(id))
			.map(({ name }) => name);
		const words = { vaults: peopleWord(names) };
		if (names.length === 1) toast(m.vault_arrived(words));
		else if (names.length > 1) toast(m.vaults_arrived(words));
	}, [state, vaults, m]);
}
