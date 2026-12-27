import { errorText, isCancelled } from "@bittery/client-runtime/presentation";
import { toast } from "@bittery/ui";

/** Says what went wrong, and answers whether nothing did. */
export async function attempt(work: () => Promise<unknown>): Promise<boolean> {
	try {
		await work();
		return true;
	} catch (error) {
		if (!isCancelled(error)) toast.error(errorText(error));
		return false;
	}
}
