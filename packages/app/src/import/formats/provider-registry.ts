import { onePassword1puxImportProvider } from "./providers/1password-1pux";
import { bitteryBttrxImportProvider } from "./providers/bittery-bttrx";
import { bitwardenImportProvider } from "./providers/bitwarden";
import { chromeImportProvider } from "./providers/chrome";
import { firefoxImportProvider } from "./providers/firefox";
import { keepassxcImportProvider } from "./providers/keepassxc";
import type { ImportProvider, ImportProviderId } from "./types";

const providers: Record<ImportProviderId, ImportProvider> = {
	"1password-1pux": onePassword1puxImportProvider,
	bitwarden: bitwardenImportProvider,
	keepassxc: keepassxcImportProvider,
	chrome: chromeImportProvider,
	firefox: firefoxImportProvider,
	"bittery-bttrx": bitteryBttrxImportProvider,
};

/** In the order in which they are offered. */
export const importProviders = Object.values(providers);

export const getImportProvider = (id: ImportProviderId): ImportProvider =>
	providers[id];
