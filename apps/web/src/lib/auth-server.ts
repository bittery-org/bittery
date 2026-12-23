import { NO_SERVER_URL, normalizeServerUrl } from "@bittery/shared/server-url";

const BOOTSTRAP_TRANSPORT_POLICY = {
	operatorEnabled: true,
	accountConfirmed: true,
} as const;

export function resolveAuthBootstrapServerUrl(value: string): string {
	const normalized = normalizeServerUrl(value, BOOTSTRAP_TRANSPORT_POLICY);
	if (!normalized) {
		throw new TypeError("Configured server URL is invalid.");
	}
	return normalized;
}

/**
 * The Server this page was loaded from, or `VITE_SERVER_URL` in development.
 */
export function getServerUrl(): string {
	const configured = import.meta.env.VITE_SERVER_URL;
	if (configured?.trim()) {
		return resolveAuthBootstrapServerUrl(configured);
	}
	if (typeof window !== "undefined") {
		return resolveAuthBootstrapServerUrl(window.location.origin);
	}
	// A prerender asks no Server.
	return NO_SERVER_URL;
}
