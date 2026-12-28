/**
 * Reader for the dev mail outbox - the JSONL file the server appends one line
 * to for every emailed verification code (`apps/server/src/services/auth_email.rs`,
 * gated on `BITTERY_ENABLE_DEV_AUTH_STUBS` + `BITTERY_DEV_MAIL_OUTBOX`).
 *
 * Codes are never exposed over the network, so this file is the only way a spec
 * can complete recovery or an email-restricted share link.
 */
import { readFile } from "node:fs/promises";
import path from "node:path";
import { fileURLToPath } from "node:url";

const webAppDir = path.resolve(
	path.dirname(fileURLToPath(import.meta.url)),
	"../..",
);

/** Matches `purpose` in the outbox line; mirrors `VerificationPurpose`. */
export type MailPurpose =
	| "recovery"
	| "share_email"
	| "email_change"
	| "email_changed_notice"
	| "password_changed_notice"
	| "secret_key_changed_notice"
	| "recovery_key_changed_notice"
	| "account_recovered_notice"
	| "test_mail";

export interface MailOutboxEntry {
	purpose: MailPurpose;
	email: string;
	/** A notice has none. */
	code?: string;
	context: Record<string, unknown>;
	/** RFC3339 with nanosecond precision; `new Date()` parses it. */
	issuedAt: string;
}

/** The file the API server writes to. */
export const MAIL_OUTBOX_PATH = path.join(
	webAppDir,
	"test-results",
	"mail-outbox.jsonl",
);

/**
 * The `since` watermark to take *before* triggering the email.
 *
 * Backdated slightly: the server stamps `issuedAt` from its own clock, and a
 * code that lands a few milliseconds "before" the watermark would be invisible
 * forever. Addresses are unique per run, so a wider window cannot match an
 * older code for the same email.
 */
export function mailOutboxNow(skewToleranceMs = 2000): Date {
	return new Date(Date.now() - skewToleranceMs);
}

function parseOutbox(contents: string): MailOutboxEntry[] {
	const entries: MailOutboxEntry[] = [];
	for (const line of contents.split("\n")) {
		const trimmed = line.trim();
		if (!trimmed) continue;
		try {
			entries.push(JSON.parse(trimmed) as MailOutboxEntry);
		} catch {
			// A torn final line means the server is mid-write; the next poll sees it whole.
		}
	}
	return entries;
}

/** Every entry currently in the outbox, oldest first. */
export async function readOutbox(
	outboxPath = MAIL_OUTBOX_PATH,
): Promise<MailOutboxEntry[]> {
	try {
		return parseOutbox(await readFile(outboxPath, "utf8"));
	} catch (error) {
		if ((error as NodeJS.ErrnoException).code === "ENOENT") {
			return [];
		}
		throw error;
	}
}

export interface WaitForMailOptions {
	purpose: MailPurpose;
	email: string;
	/** Ignore anything issued before this; take it with `mailOutboxNow()`. */
	since: Date;
	/** Extra predicate, e.g. matching `context.shareLinkId`. */
	match?: (entry: MailOutboxEntry) => boolean;
	timeoutMs?: number;
	pollIntervalMs?: number;
	outboxPath?: string;
}

function describeFailure(
	options: WaitForMailOptions,
	outboxPath: string,
	entries: MailOutboxEntry[],
	timeoutMs: number,
): string {
	const tail = entries.slice(-10);
	const rendered = tail.length
		? tail
				.map(
					(entry) =>
						`  ${entry.issuedAt} ${entry.purpose} ${entry.email} ${entry.code} ${JSON.stringify(entry.context)}`,
				)
				.join("\n")
		: "  (outbox is empty)";
	return [
		`No ${options.purpose} code for ${options.email} appeared within ${timeoutMs}ms.`,
		`Outbox: ${outboxPath}`,
		`Waiting for entries issued at or after ${options.since.toISOString()}.`,
		`Last ${tail.length} of ${entries.length} entries:`,
		rendered,
		entries.length === 0
			? "An empty outbox usually means the API server was started without BITTERY_ENABLE_DEV_AUTH_STUBS=true and BITTERY_DEV_MAIL_OUTBOX, or the request never reached it."
			: "Entries exist but none matched - check the address casing and the purpose.",
	].join("\n");
}

/**
 * Newest matching entry wins: a resend must supersede the code it replaced.
 */
export async function waitForMail(
	options: WaitForMailOptions,
): Promise<MailOutboxEntry> {
	const outboxPath = options.outboxPath ?? MAIL_OUTBOX_PATH;
	const timeoutMs = options.timeoutMs ?? 30000;
	const pollIntervalMs = options.pollIntervalMs ?? 100;
	const email = options.email.trim().toLowerCase();
	const sinceMs = options.since.getTime();
	const deadline = Date.now() + timeoutMs;

	let entries: MailOutboxEntry[] = [];
	for (;;) {
		entries = await readOutbox(outboxPath);
		for (let index = entries.length - 1; index >= 0; index--) {
			const entry = entries[index];
			if (!entry) continue;
			if (entry.purpose !== options.purpose) continue;
			if (entry.email.trim().toLowerCase() !== email) continue;
			if (new Date(entry.issuedAt).getTime() < sinceMs) continue;
			if (options.match && !options.match(entry)) continue;
			return entry;
		}
		if (Date.now() >= deadline) break;
		await new Promise((resolve) => setTimeout(resolve, pollIntervalMs));
	}

	throw new Error(describeFailure(options, outboxPath, entries, timeoutMs));
}

/** The 6-digit code of the newest matching outbox entry, or nothing for a notice. */
export async function waitForCode(
	options: WaitForMailOptions,
): Promise<string> {
	return (await waitForMail(options)).code ?? "";
}
