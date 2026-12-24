import type { m as messages } from "@bittery/i18n/paraglide/messages";
import {
	IconBriefcase,
	IconCar,
	IconFolder,
	IconGamepad,
	IconGraduationCap,
	IconHammer,
	IconHeart,
	IconHouse,
	IconLeaf,
	IconMusic,
	IconPasskey,
	IconPiggyBank,
	IconPlane,
	IconShield,
	IconTerminal,
	IconUserRound,
} from "@bittery/ui/icons";

type Messages = typeof messages;

/** The signs a Vault can have. `value` is what is stored, so it stays as it is. */
export const vaultIcons = [
	{
		value: "person",
		label: (m: Messages) => m.sign_person(),
		Icon: IconUserRound,
	},
	{ value: "heart", label: (m: Messages) => m.sign_heart(), Icon: IconHeart },
	{ value: "house", label: (m: Messages) => m.sign_house(), Icon: IconHouse },
	{
		value: "hammer",
		label: (m: Messages) => m.sign_hammer(),
		Icon: IconHammer,
	},
	{
		value: "school",
		label: (m: Messages) => m.sign_school(),
		Icon: IconGraduationCap,
	},
	{
		value: "briefcase",
		label: (m: Messages) => m.sign_briefcase(),
		Icon: IconBriefcase,
	},
	{ value: "key", label: (m: Messages) => m.sign_key(), Icon: IconPasskey },
	{
		value: "shield",
		label: (m: Messages) => m.sign_shield(),
		Icon: IconShield,
	},
	{
		value: "folder",
		label: (m: Messages) => m.sign_folder(),
		Icon: IconFolder,
	},
	{ value: "car", label: (m: Messages) => m.sign_car(), Icon: IconCar },
	{
		value: "piggy_bank",
		label: (m: Messages) => m.sign_piggy_bank(),
		Icon: IconPiggyBank,
	},
	{ value: "plane", label: (m: Messages) => m.sign_plane(), Icon: IconPlane },
	{ value: "music", label: (m: Messages) => m.sign_music(), Icon: IconMusic },
	{ value: "games", label: (m: Messages) => m.sign_games(), Icon: IconGamepad },
	{ value: "leaf", label: (m: Messages) => m.sign_leaf(), Icon: IconLeaf },
	{
		value: "square_terminal",
		label: (m: Messages) => m.sign_terminal(),
		Icon: IconTerminal,
	},
];

/** Words in a name, German and English, that say which sign fits. */
const HINTS: readonly [string, RegExp][] = [
	["house", /haus|wohn|hotel|ferien|immobil|garten|miet|\bhome|house|garden/],
	["school", /schul|kita|\buni|studi|kurs|school|course/],
	["car", /auto|kfz|fahr|werkstatt|\bcars?\b|vehicle|garage/],
	[
		"heart",
		/famil|\boma|\bopa|eltern|kinder|praxis|arzt|pflege|parents|health/,
	],
	["plane", /reise|urlaub|flug|travel|trip|holiday|vacation/],
	["piggy_bank", /bank|geld|steuer|finanz|buchhalt|money|\btax|savings/],
	["music", /musik|\bband|chor|music|choir/],
	["games", /spiel|game/],
	["hammer", /\bbau|handwerk|schreiner|tischler|elektro|workshop/],
	["leaf", /blum|\bbio|gärtner|\bwein|flower/],
	["square_terminal", /server|admin|technik|hosting|develop/],
	[
		"briefcase",
		/gmbh|kanzlei|büro|firma|arbeit|agentur|verein|\bag\b|\bwork\b|office|client/,
	],
];

/** The sign that a name suggests, until somebody chooses one. */
export const iconFor = (name: string): string =>
	HINTS.find(([, words]) => words.test(name.toLowerCase()))?.[0] ?? "folder";
