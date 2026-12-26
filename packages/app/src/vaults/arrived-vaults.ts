import { useI18n } from "@bittery/i18n/react";
import { useEffect, useRef } from "react";
import { useToast } from "../frame/messages";
import { useItems } from "../items/items-provider";
import { peopleWord } from "./people";

/** Vaults that somebody gives together arrive one after the other within a few seconds. */
const TOGETHER_MS = 10_000;

/** Says when somebody has given this person Vaults, on whatever page they are. */
export function useArrivedVaults() {
	const { m } = useI18n();
	const toast = useToast();
	const { state, vaults } = useItems();
	/** Every Vault since the app was opened, so that one that was only hidden for a while is not new. */
	const known = useRef<Set<string> | null>(null);
	const arrived = useRef<{ names: string[]; at: number }>({ names: [], at: 0 });
	useEffect(() => {
		if (state !== "ready") return;
		const before = known.current;
		known.current = new Set([...(before ?? []), ...vaults.map(({ id }) => id)]);
		if (!before) return;
		const names = vaults
			.filter(({ id, role }) => role !== "owner" && !before.has(id))
			.map(({ name }) => name);
		if (names.length === 0) return;
		const now = Date.now();
		const { names: earlier, at } = arrived.current;
		const all = now - at < TOGETHER_MS ? [...earlier, ...names] : names;
		arrived.current = { names: all, at: now };
		const words = { vaults: peopleWord(all) };
		toast(all.length === 1 ? m.vault_arrived(words) : m.vaults_arrived(words), {
			id: "vaults-arrived",
		});
	}, [state, vaults, m, toast]);
}
