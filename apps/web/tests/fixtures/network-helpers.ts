import type { Page } from "@playwright/test";

/**
 * API error responses for testing error handling.
 *
 * The server answers every failure with an RFC 9457 problem document
 * (`apps/server/src/http/api/error.rs`), and the client only reads one whose
 * `status`, `title`, `code` and `type` are all present and agree with the response
 * (`packages/api-contract/src/errors.ts`) - so an injected failure has to be shaped
 * like one or it exercises the fallback instead of the real error path.
 */
function problem(
	status: number,
	code: string,
	title: string,
	detail: string,
): { status: number; body: ApiProblemBody } {
	return {
		status,
		body: {
			type: `https://bittery.com/problems/${code.toLowerCase().replaceAll("_", "-")}`,
			title,
			status,
			code,
			detail,
			instance: "/api/v1",
			requestId: "e2e-request",
			retryable: status === 429 || status === 503,
		},
	};
}

export interface ApiProblemBody {
	type: string;
	title: string;
	status: number;
	code: string;
	detail: string;
	instance: string;
	requestId: string;
	retryable: boolean;
}

export const ApiErrors = {
	INTERNAL_SERVER_ERROR: problem(
		500,
		"INTERNAL_ERROR",
		"Internal Server Error",
		"Something went wrong on the server.",
	),
	RATE_LIMITED: problem(
		429,
		"RATE_LIMITED",
		"Too Many Requests",
		"Too many requests were sent in a row.",
	),
	SERVICE_UNAVAILABLE: problem(
		503,
		"SERVICE_UNAVAILABLE",
		"Service Unavailable",
		"The service is temporarily unavailable.",
	),
};

/** What stands between one page and the Server. */
export class NetworkSimulator {
	private readonly patterns = new Set<string>();

	constructor(private readonly page: Page) {}

	private async route(
		pattern: string,
		handler: Parameters<Page["route"]>[1],
	): Promise<void> {
		this.patterns.add(pattern);
		await this.page.route(pattern, handler);
	}

	/** Every request waits until the function that comes back is called. */
	async holdRequests(pattern: string): Promise<() => void> {
		let release = () => {};
		const released = new Promise<void>((resolve) => {
			release = resolve;
		});
		await this.route(pattern, async (route) => {
			await released;
			await route.continue();
		});
		return release;
	}

	async simulateApiFailure(
		pattern: string,
		error: keyof typeof ApiErrors,
	): Promise<void> {
		const { status, body } = ApiErrors[error];
		await this.route(pattern, (route) =>
			route.fulfill({
				status,
				contentType: "application/problem+json",
				body: JSON.stringify(body),
			}),
		);
	}

	async simulateDnsFailure(pattern: string): Promise<void> {
		await this.route(pattern, (route) => route.abort("namenotresolved"));
	}

	async clearInterceptions(): Promise<void> {
		for (const pattern of this.patterns) await this.page.unroute(pattern);
		this.patterns.clear();
	}
}
