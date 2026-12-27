import type { RuntimeBiometricAvailability } from "@bittery/client-runtime/client";
import {
	useRuntimeClient,
	useRuntimeSession,
} from "@bittery/client-runtime/react";
import type { m as messages } from "@bittery/i18n/paraglide/messages";
import { useQuery } from "@tanstack/react-query";

type Hardware = RuntimeBiometricAvailability["hardware"];

const BIOMETRICS = ["biometrics"] as const;

/** What this Device can do for these Accounts. A browser can do nothing, and Core says so. */
export function useBiometrics() {
	const runtime = useRuntimeClient();
	const { accounts } = useRuntimeSession();
	const accountIds = accounts.map(({ accountId }) => accountId);
	return useQuery({
		queryKey: [...BIOMETRICS, ...accountIds],
		queryFn: () => runtime.biometricAvailability(accountIds),
		enabled: accountIds.length > 0,
		// The system can answer even when this Device has no network.
		networkMode: "always",
		// Somebody can switch it on or off in the settings of the system meanwhile.
		staleTime: 0,
		meta: { showsOwnError: true },
	});
}
useBiometrics.key = BIOMETRICS;

/** What the system calls it. */
export function wayOf({ kind }: Hardware, m: typeof messages): string {
	switch (kind) {
		case "touchId":
			return "Touch ID";
		case "faceId":
			return "Face ID";
		case "windowsHello":
			return "Windows Hello";
		default:
			return m.biometric_fingerprint();
	}
}
