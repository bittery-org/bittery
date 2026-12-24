import type { RuntimeVaultOption } from "@bittery/client-runtime/presentation";
import { FoundText } from "@bittery/ui";
import { useItems } from "../items/items-provider";

/** From here on a name rarely fits, and its end is what tells it from the others. */
const LONG = 24;

/** How many words a Vault has in common with the beginning of another one's name. */
function wordsInCommon(name: string, vaults: readonly RuntimeVaultOption[]) {
	const words = name.split(" ");
	let most = 0;
	for (const other of vaults) {
		if (other.name === name) continue;
		const others = other.name.split(" ");
		let same = 0;
		while (same < words.length - 1 && words[same] === others[same]) same++;
		most = Math.max(most, same);
	}
	return most;
}

/**
 * The name of a Vault in one line. "Stadtwerke Nordhausen Bäder" and "Stadtwerke Nordhausen Energie"
 * are cut in front, where they are the same.
 */
export function VaultName({
	vault,
	query = "",
}: {
	vault: Pick<RuntimeVaultOption, "name">;
	query?: string;
}) {
	const { vaults } = useItems();
	const { name } = vault;
	const common = name.length > LONG ? wordsInCommon(name, vaults) : 0;
	if (common === 0)
		return (
			<span className="truncate">
				<FoundText query={query}>{name}</FoundText>
			</span>
		);
	const words = name.split(" ");
	return (
		<span className="flex min-w-0 whitespace-pre" title={name}>
			<span className="min-w-[min(5.75rem,52%)] shrink-1000 truncate">
				<FoundText query={query}>{words.slice(0, common).join(" ")}</FoundText>
			</span>
			<span className="min-w-0 truncate">
				<FoundText
					query={query}
				>{` ${words.slice(common).join(" ")}`}</FoundText>
			</span>
		</span>
	);
}
