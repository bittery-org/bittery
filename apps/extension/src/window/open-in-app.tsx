import { wayOf } from "@bittery/app/for-extension";
import type { RuntimeSessionSnapshot } from "@bittery/client-runtime/client";
import { Button } from "@bittery/ui";
import { IconFingerprint } from "@bittery/ui/icons";
import type { ReactNode } from "react";
import { useI18n } from "@/providers/i18n-provider";
import { tellApp, useApp, useIsReadable } from "./app";

/** The ways to open an Account in the desktop app, for every page that needs it open. */
export function OpenInApp({
	account,
	children,
}: {
	account: RuntimeSessionSnapshot["accounts"][number] | undefined;
	children: (text: string, buttons: ReactNode) => ReactNode;
}) {
	const { m } = useI18n();
	const biometrics = useApp()?.biometrics ?? null;
	const isReadable = useIsReadable();
	const isOpenThere = account?.inDesktopApp === "unlocked";
	const hasFinger = biometrics !== null && !isOpenThere;
	const way = hasFinger ? wayOf(biometrics, m) : "";
	const unlock = (withBiometrics: boolean) => {
		if (isReadable) void tellApp({ type: "unlock", withBiometrics });
	};
	return children(
		!hasFinger
			? m.window_app_text_password()
			: biometrics.kind === "touchId"
				? m.window_app_text_touch()
				: m.window_app_text_way({ way }),
		<div className="mt-auto grid gap-1.5">
			<Button
				// biome-ignore lint/a11y/noAutofocus: the window asks for nothing else
				autoFocus
				variant="main"
				size="big"
				className="h-11"
				onClick={() => unlock(hasFinger)}
			>
				{hasFinger && <IconFingerprint />}
				{hasFinger
					? way
					: isOpenThere
						? m.unlock_action()
						: m.window_app_password()}
			</Button>
			{hasFinger && (
				<Button variant="quiet" onClick={() => unlock(false)}>
					{m.window_app_password()}
				</Button>
			)}
		</div>,
	);
}
