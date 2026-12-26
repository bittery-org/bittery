import type {
	ImportErrorCode,
	ImportFormat,
	ImportVaultName,
	ImportWarning,
} from "@bittery/client-runtime/protocol";

export type {
	ImportFormat as ImportProviderId,
	ImportVaultName as ImportSourceVaultNameCode,
	ImportWarning,
};
export type ImportMessageParams = ImportWarning["params"];

export class ImportProviderError extends Error {
	constructor(
		readonly code: ImportErrorCode,
		readonly params?: ImportMessageParams,
	) {
		super(code);
		this.name = "ImportProviderError";
	}
}

/** Only presentation lives here. Core owns the formats, file checks and conversions. */
interface Picker {
	title: string;
	fileAccept: string;
	multiple?: boolean;
	archive?: boolean;
	unlockHelp?: "import_bitwarden_help" | "import_kdbx_help";
	keyFile?: boolean;
	help?: "import_dashlane_help";
	hint?: "import_csv_1password";
}
const pickers: Record<ImportFormat, Picker> = {
	"1password-1pux": { title: "1Password", fileAccept: ".1pux", archive: true },
	"1password-csv": {
		title: "1Password 8",
		hint: "import_csv_1password",
		fileAccept: ".csv",
	},
	safari: { title: "Apple Passwords / Safari", fileAccept: ".csv" },
	bitwarden: {
		title: "Bitwarden",
		fileAccept: ".json,.csv",
		unlockHelp: "import_bitwarden_help",
	},
	dashlane: {
		title: "Dashlane",
		fileAccept: ".zip,.csv",
		multiple: true,
		help: "import_dashlane_help",
	},
	kdbx: {
		title: "KeePass / KeePassXC",
		fileAccept: ".kdbx",
		keyFile: true,
		unlockHelp: "import_kdbx_help",
	},
	keepass1: { title: "KeePass 1.x", fileAccept: ".csv" },
	keepassxc: { title: "KeePassXC", fileAccept: ".csv" },
	lastpass: { title: "LastPass", fileAccept: ".csv" },
	nordpass: { title: "NordPass", fileAccept: ".csv" },
	chrome: { title: "Chrome", fileAccept: ".csv" },
	firefox: { title: "Firefox", fileAccept: ".csv" },
	"bittery-bttrx": { title: "Bittery", fileAccept: ".bttrx", archive: true },
};

export const importProviders = (Object.keys(pickers) as ImportFormat[]).map(
	(id) => ({ id, ...pickers[id] }),
);
export const getImportProvider = (id: ImportFormat) => pickers[id];
