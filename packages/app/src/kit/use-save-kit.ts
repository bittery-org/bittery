import type { EmergencyKit } from "@bittery/client-runtime/client";
import { useRuntimeClient } from "@bittery/client-runtime/react";
import { useI18n } from "@bittery/i18n/react";
import { toast } from "@bittery/ui";
import { downloadKit } from "./kit-file";

/** Puts the kit where the browser puts downloads, and answers whether that worked. */
export function useSaveKit() {
	const { m } = useI18n();
	const runtime = useRuntimeClient();
	return async (kit: EmergencyKit, name: string): Promise<boolean> => {
		try {
			// A sheet without its code still has both keys.
			const text = await runtime.writeEmergencyKit(kit).catch(() => null);
			await downloadKit({ kit, name, text });
			toast(m.kit_downloaded());
			return true;
		} catch {
			toast.error(m.kit_download_failed());
			return false;
		}
	};
}
