import { useI18n } from "@bittery/i18n/react";
import { QuestionPoints } from "@bittery/ui";
import { IconEye, IconLogOut } from "@bittery/ui/icons";
import { useItems } from "../items/items-provider";
import { countPasswordsSeen } from "./passwords-seen";

/** What somebody has to know before they take these Vaults from a person. */
export function WhatLeavingMeans({
	name,
	access,
	vaultIds,
}: {
	name: string;
	/** What happens to the access of the person. */
	access: string;
	vaultIds: readonly string[];
}) {
	const { m } = useI18n();
	const { items, trashedItems } = useItems();
	const count = countPasswordsSeen(items, trashedItems, vaultIds);
	return (
		<QuestionPoints
			points={[
				{
					sign: <IconLogOut />,
					title: m.members_remove_at_once(),
					text: access,
				},
				...(count > 0
					? [
							{
								sign: <IconEye />,
								title:
									count === 1
										? m.members_could_see_one({ name })
										: m.members_could_see({ name, count }),
								text: m.members_could_see_text(),
							},
						]
					: []),
			]}
		/>
	);
}
