import {
	IconBanknote,
	IconBriefcase,
	IconCar,
	IconFolder,
	IconHeart,
	IconKey,
	IconLock,
	IconMusic,
	IconPiggyBank,
	IconPlane,
	IconShieldCheck,
	IconSparkles,
	IconSquareTerminal,
	IconUsers,
} from "@bittery/ui/icons";

/** The signs a Vault can have. `value` is what is stored, so it stays as it is. */
export const vaultIcons = [
	{ value: "lock", label: "Lock", Icon: IconLock },
	{ value: "shield", label: "Shield", Icon: IconShieldCheck },
	{ value: "users", label: "Users", Icon: IconUsers },
	{ value: "briefcase", label: "Briefcase", Icon: IconBriefcase },
	{ value: "key", label: "Key", Icon: IconKey },
	{ value: "folder", label: "Folder", Icon: IconFolder },
	{ value: "star", label: "Star", Icon: IconSparkles },
	{ value: "heart", label: "Heart", Icon: IconHeart },
	{ value: "car", label: "Car", Icon: IconCar },
	{ value: "piggy_bank", label: "Piggy Bank", Icon: IconPiggyBank },
	{ value: "money_dollar", label: "Money Dollar", Icon: IconBanknote },
	{ value: "music", label: "Music", Icon: IconMusic },
	{ value: "plane", label: "Plane", Icon: IconPlane },
	{ value: "square_terminal", label: "Terminal", Icon: IconSquareTerminal },
];
