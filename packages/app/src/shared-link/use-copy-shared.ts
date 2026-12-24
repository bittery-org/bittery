import { useI18n } from "@bittery/i18n/react";
import { copyText, toast } from "@bittery/ui";

/** Copies one value and says so. A secret leaves the clipboard after a while. */
export function useCopyShared() {
	const { m } = useI18n();
	return (text: string, label: string, place: string, isSecret: boolean) =>
		void copyText(text, {
			place,
			isSecret,
			announcement: isSecret
				? m.item_copied_secret({ label })
				: m.item_copied({ label }),
		}).catch(() => toast.error(m.vaults_detail_items_copy_toast_failed()));
}
