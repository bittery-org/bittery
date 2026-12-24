import type { CompiledMessages } from "@bittery/i18n";
import { copyText } from "../lib/clipboard";
import { toast } from "./message";

/** For pages that are not rebuilt yet. New ones take `CopyButton`, which says it where the person looks. */
export async function copyWithToast(
	text: string | null | undefined,
	label: string,
	m: CompiledMessages,
	{ isSecret }: { isSecret: boolean },
): Promise<boolean> {
	if (!text) {
		toast.error(m.vaults_detail_items_copy_toast_empty({ label }));
		return false;
	}
	try {
		await copyText(text, { isSecret });
		toast.success(m.vaults_detail_items_copy_toast_success({ label }));
		return true;
	} catch {
		toast.error(m.vaults_detail_items_copy_toast_failed());
		return false;
	}
}
