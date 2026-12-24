import { useI18n } from "@bittery/i18n/react";
import { IconTriangleAlert } from "@bittery/ui/icons";
import { Link } from "@tanstack/react-router";
import type { Item } from "../items/items-provider";
import { useGroupOf } from "./password-reports";

/** In an open login: what is wrong with its password, and the way to a better one. */
export function PasswordHint({ item }: { item: Item }) {
	const { m } = useI18n();
	const group = useGroupOf(item);
	if (!group || item.unsaved) return null;
	return (
		<p className="relative flex min-h-11 items-center gap-2 border-t px-inset text-ink-soft text-small phone:px-4">
			<IconTriangleAlert className="shrink-0 text-danger-ink" />
			{group.problem === "leaked"
				? m.password_leaked()
				: group.problem === "reused"
					? m.password_reused()
					: m.password_guessable()}
			<Link
				to="/security"
				search={{ itemId: item.id }}
				className="ml-auto whitespace-nowrap rounded-in font-medium text-brand"
			>
				{m.password_change_now()}
			</Link>
		</p>
	);
}
