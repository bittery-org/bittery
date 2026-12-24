import { NO_SERVER_URL } from "@bittery/shared/server-url";

/** The Server this page was loaded from. The cookie that opens it goes to no other one. */
export function getServerUrl(): string {
	// A prerender asks no Server.
	return typeof window === "undefined" ? NO_SERVER_URL : window.location.origin;
}
