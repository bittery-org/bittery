import {
	IconHistory as History,
	IconLayoutGrid as Home,
	IconLock as Lock,
	IconSettings as Settings,
	IconShieldCheck as ShieldCheck,
	IconUsers as Users,
} from "@bittery/ui/icons";
import type { ComponentType } from "react";

type NavPath =
	"/home" | "/security" | "/team" | "/admin" | "/vaults" | "/settings";

type TeamRole = "owner" | "admin" | "member";

type NavIcon = ComponentType<{ className?: string }>;

export interface AppNavItem {
	path: NavPath;
	label: string;
	icon: NavIcon;
	requiresRoles?: readonly TeamRole[];
}

export const appNavItems: readonly AppNavItem[] = [
	{
		path: "/home",
		icon: Home,
		label: "Dashboard",
	},
	{
		path: "/security",
		icon: ShieldCheck,
		label: "Sentinel",
	},
	{
		path: "/vaults",
		icon: Lock,
		label: "Vaults",
	},
	{
		path: "/team",
		icon: Users,
		label: "Team",
	},
	{
		path: "/admin",
		icon: History,
		label: "Admin",
		requiresRoles: ["owner", "admin"],
	},
	{
		path: "/settings",
		icon: Settings,
		label: "Settings",
	},
];

/** Without a known Role, entries that need one stay hidden. */
export function filterNavItems(
	items: readonly AppNavItem[],
	role: TeamRole | undefined,
): AppNavItem[] {
	return items.filter(
		({ requiresRoles }) =>
			!requiresRoles || (role !== undefined && requiresRoles.includes(role)),
	);
}
