import { useI18n } from "@bittery/i18n/react";
import { Chooser, cn, TagDot } from "@bittery/ui";
import { IconChevronDown } from "@bittery/ui/icons";
import { Link, useNavigate, useParams } from "@tanstack/react-router";
import { useItems } from "../items/items-provider";
import { tagChoices } from "../items/tag-choices";
import { MOST_RECENT, VaultSign, vaultChoices } from "../vaults/vault-look";
import { useFrame } from "./frame-context";

const pill =
	"inline-flex h-7 shrink-0 items-center gap-2 whitespace-nowrap rounded-full px-2 font-quiet text-ink-soft text-small transition-colors hover:text-ink data-popup-open:bg-quiet-strong data-popup-open:text-ink aria-[current]:bg-key aria-[current]:font-medium aria-[current]:text-ink aria-[current]:shadow-key phone:relative phone:h-9 phone:px-3 phone:after:absolute phone:after:inset-x-0 phone:after:-inset-y-1 [&>.lucide]:-mr-0.5 [&>.lucide]:size-3.5";

/** What the left column is for, where there is no room for one. */
export function PhoneFilters() {
	const { m } = useI18n();
	const navigate = useNavigate();
	const { newVault } = useFrame();
	const {
		items,
		sortedVaults,
		recentVaultIds,
		state,
		tags,
		tagColor,
		vaultById,
	} = useItems();
	const { vaultId, tagName } = useParams({ strict: false }) as {
		vaultId?: string;
		tagName?: string;
	};
	const tag = tagName && decodeURIComponent(tagName);
	const vault = vaultId ? vaultById.get(vaultId) : undefined;
	const hasNothing =
		state === "ready" && items.length === 0 && sortedVaults.length < 2;
	return (
		<nav
			aria-label={m.vaults()}
			className={cn(
				"steps-back mt-1.5 flex h-8 items-center gap-1 columns:hidden phone:-mx-4 phone:-my-1 phone:h-11 phone:overflow-x-auto phone:px-4 phone:[scrollbar-width:none]",
				hasNothing && "invisible",
			)}
		>
			<Link
				to="/vaults"
				activeOptions={{ exact: true, includeSearch: false }}
				activeProps={{ "aria-current": "page" }}
				className={pill}
			>
				{m.all()}
			</Link>
			<Link
				to="/vaults/favorites"
				activeOptions={{ includeSearch: false }}
				activeProps={{ "aria-current": "page" }}
				className={pill}
			>
				{m.favorites()}
			</Link>
			<Chooser
				title={m.vault_open()}
				ask={m.vault_find()}
				options={vaultChoices(sortedVaults)}
				first={recentVaultIds.slice(0, MOST_RECENT)}
				value={vaultId ?? null}
				onChoose={(id) =>
					navigate({ to: "/vaults/$vaultId", params: { vaultId: id } })
				}
				more={{ label: m.vault_new(), onClick: newVault }}
				trigger={
					<button
						type="button"
						aria-current={vault ? "true" : undefined}
						className={pill}
					>
						{vault && <VaultSign vault={vault} />}
						{m.vault()}
						<IconChevronDown />
					</button>
				}
			/>
			<Chooser
				title={m.tag_choose()}
				ask={m.tag_find()}
				options={tagChoices(tags, tagColor)}
				first={tags.slice(0, 5)}
				firstLabel={m.used_often()}
				value={tag ?? null}
				onChoose={(next) =>
					navigate({
						to: "/vaults/tag/$tagName",
						params: { tagName: encodeURIComponent(next) },
					})
				}
				trigger={
					<button
						type="button"
						disabled={tags.length === 0}
						aria-current={tag ? "true" : undefined}
						className={cn(pill, "disabled:opacity-45")}
					>
						{tag && <TagDot color={tagColor(tag)} />}
						{m.tag()}
						<IconChevronDown />
					</button>
				}
			/>
		</nav>
	);
}
