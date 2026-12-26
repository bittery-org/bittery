import type { EmergencyKit } from "@bittery/client-runtime/client";
import { useRuntimeClient } from "@bittery/client-runtime/react";
import { useI18n } from "@bittery/i18n/react";
import { toast } from "@bittery/ui";
import { downloadKit } from "./kit-file";

/** Saves the kit as a file, and answers whether the person has it now. */
export function useSaveKit() {
	const { m } = useI18n();
	const runtime = useRuntimeClient();
	return async (kit: EmergencyKit, name: string): Promise<boolean> => {
		try {
			// A sheet without its code still has both keys.
			const text = await runtime.writeEmergencyKit(kit).catch(() => null);
			if (!(await downloadKit({ kit, name, text }))) return false;
			toast(m.kit_downloaded());
			return true;
		} catch {
			toast.error(m.kit_download_failed());
			return false;
		}
	};
}
