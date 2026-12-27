import { useRuntimeCurrentUser } from "@bittery/client-runtime/react";
import { m } from "@bittery/i18n/paraglide/messages";
import { fits, plain } from "@bittery/ui";
import {
	IconFolder,
	IconImport,
	IconLaptop,
	IconLink,
	IconLock,
	IconMessage,
	IconMonitor,
	IconPlane,
	IconPlus,
	IconSettings,
	IconShield,
	IconTrash,
	IconUserPlus,
	IconUsers,
} from "@bittery/ui/icons";
import { useNavigate } from "@tanstack/react-router";
import { useTheme } from "next-themes";
import { useLock } from "../frame/account-menu";
import { useFrame } from "../frame/frame-context";
import { useItemActions } from "../items/item-actions";

export interface Command {
	id: string;
	label: string;
	Sign: typeof IconPlus;
	/** Other words for it, which somebody may type. */
	words: string;
	/** Stands there before anybody types. */
	isCommon?: boolean;
	run: () => void;
}

/** What somebody can do from the search. */
export function useCommands(): Command[] {
	const navigate = useNavigate();
	const { create } = useItemActions();
	const { newVault, invite } = useFrame();
	const me = useRuntimeCurrentUser();
	const canInvite = me.status === "ready" && me.data.role !== "member";
	const { resolvedTheme, setTheme } = useTheme();
	const lock = useLock();
	return [
		{
			id: "new-item",
			label: m.item_new(),
			Sign: IconPlus,
			words: m.command_words_new_item(),
			isCommon: true,
			run: () => create(),
		},
		{
			id: "new-vault",
			label: m.vault_new(),
			Sign: IconFolder,
			words: m.command_words_new_vault(),
			run: newVault,
		},
		...(canInvite && invite
			? [
					{
						id: "invite",
						label: m.invite_person(),
						Sign: IconUserPlus,
						words: m.command_words_invite(),
						isCommon: true,
						run: () => {
							void navigate({ to: "/team" });
							invite();
						},
					},
				]
			: []),
		{
			id: "security",
			label: m.security(),
			Sign: IconShield,
			words: m.command_words_security(),
			run: () => navigate({ to: "/security" }),
		},
		{
			id: "team",
			label: m.nav_item_team(),
			Sign: IconUsers,
			words: m.command_words_team(),
			run: () => navigate({ to: "/team" }),
		},
		{
			id: "settings",
			label: m.settings(),
			Sign: IconSettings,
			words: m.command_words_settings(),
			isCommon: true,
			run: () => navigate({ to: "/settings" }),
		},
		{
			id: "import",
			label: m.import_items(),
			Sign: IconImport,
			words: "1password bitwarden chrome firefox keepass",
			isCommon: true,
			run: () => navigate({ to: "/settings", search: { setting: "import" } }),
		},
		{
			id: "devices",
			label: m.devices(),
			Sign: IconLaptop,
			words: m.command_words_devices(),
			run: () => navigate({ to: "/settings", search: { setting: "devices" } }),
		},
		{
			id: "words",
			label: m.own_words(),
			Sign: IconMessage,
			words: m.command_words_words(),
			run: () => navigate({ to: "/settings", search: { setting: "words" } }),
		},
		{
			id: "travel",
			label: m.travel(),
			Sign: IconPlane,
			words: m.command_words_travel(),
			run: () => navigate({ to: "/settings", search: { setting: "travel" } }),
		},
		{
			id: "links",
			label: m.item_share_history(),
			Sign: IconLink,
			words: m.command_words_links(),
			run: () => navigate({ to: "/vaults/links" }),
		},
		{
			id: "trash",
			label: m.trash(),
			Sign: IconTrash,
			words: m.command_words_trash(),
			run: () => navigate({ to: "/vaults/trash" }),
		},
		{
			id: "theme",
			label: m.command_theme(),
			Sign: IconMonitor,
			words: m.command_words_theme(),
			isCommon: true,
			run: () => setTheme(resolvedTheme === "dark" ? "light" : "dark"),
		},
		{
			id: "lock",
			label: m.lock(),
			Sign: IconLock,
			words: m.command_words_lock(),
			isCommon: true,
			run: lock,
		},
	];
}

const MOST = 4;

export function findCommands(commands: Command[], query: string): Command[] {
	const typed = plain(query.trim());
	if (typed === "") return commands.filter(({ isCommon }) => isCommon);
	return commands
		.filter(
			({ label, words }) =>
				fits(label, typed) ||
				(typed.length > 2 &&
					plain(words)
						.split(" ")
						.some((word) => word.startsWith(typed))),
		)
		.slice(0, MOST);
}
