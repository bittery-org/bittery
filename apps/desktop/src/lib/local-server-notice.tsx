import { useI18n } from "@bittery/i18n/react";
import { toast } from "@bittery/ui";
import { useEffect } from "react";
import { resumeLocalServer } from "./native";

/** Leave access to the saved copy open when the Server could not start. */
export function LocalServerNotice() {
	const { m } = useI18n();
	useEffect(() => {
		let ended = false;
		const warn = () => {
			if (ended) return;
			toast.warning(m.desktop_server_offline(), {
				action: {
					label: m.desktop_server_retry(),
					onClick: () => void resumeLocalServer().catch(warn),
				},
			});
		};
		void resumeLocalServer().catch(warn);
		return () => {
			ended = true;
		};
	}, [m]);
	return null;
}
