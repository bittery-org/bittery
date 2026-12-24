import { useI18n } from "@bittery/i18n/react";
import { IconTriangleAlert } from "@bittery/ui/icons";
import { Link } from "@tanstack/react-router";
import type { Item } from "../items/items-provider";
import { useWhoSaw } from "../team/former-member";
import { firstNameOf } from "../vaults/people";
import { useGroupOf } from "./password-reports";

/** In an open login: what is wrong with its password, and the way to a better one. */
export function PasswordHint({ item }: { item: Item }) {
	const { m } = useI18n();
	const group = useGroupOf(item);
	const former = useWhoSaw(item);
	if ((!group && !former) || item.unsaved || item.ownVersion) return null;
	return (
		<p className="relative flex min-h-11 items-center gap-2 border-t px-inset text-ink-soft text-small phone:px-4">
			<IconTriangleAlert className="shrink-0 text-danger-ink" />
			{group
				? group.problem === "leaked"
					? m.password_leaked()
					: group.problem === "reused"
						? m.password_reused()
						: m.password_guessable()
				: m.password_seen({ name: firstNameOf(former?.name ?? "") })}
			<Link
				{...(group || !former
					? { to: "/security" }
					: {
							to: "/team/former/$userId",
							params: { userId: former.userId },
						})}
				search={{ itemId: item.id }}
				className="ml-auto whitespace-nowrap rounded-in font-medium text-brand"
			>
				{m.password_change_now()}
			</Link>
		</p>
	);
}
