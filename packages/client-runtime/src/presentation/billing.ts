import type {
	RuntimeAttachmentUsage,
	RuntimeBillingEntitlements,
	RuntimeBillingStatus,
	RuntimeClient,
} from "../client";
import { serverReadKey, serverReadQuery } from "./server-read";

/**
 * The three online-only Billing reads. Each resource has exactly one query key, shared by its
 * hook and by non-React callers such as route guards, so one invalidation reaches all of them.
 */
export const BILLING_SERVER_READS = Object.freeze({
	entitlements: "billingEntitlements",
	status: "billingStatus",
	attachmentUsage: "attachmentUsage",
} as const);

export function readEntitlements(
	runtime: RuntimeClient,
	accountId: string,
	signal: AbortSignal,
): Promise<RuntimeBillingEntitlements> {
	return runtime.readEntitlements({ accountId }, { signal });
}

export function readBillingStatus(
	runtime: RuntimeClient,
	accountId: string,
	signal: AbortSignal,
): Promise<RuntimeBillingStatus> {
	return runtime.readBillingStatus({ accountId }, { signal });
}

export function readAttachmentUsage(
	runtime: RuntimeClient,
	accountId: string,
	signal: AbortSignal,
): Promise<RuntimeAttachmentUsage> {
	return runtime.readAttachmentUsage({ accountId }, { signal });
}

/** Prefix keys that invalidate every Account's Billing reads, e.g. after a checkout returns. */
export function billingServerReadKeys() {
	return Object.values(BILLING_SERVER_READS).map((resource) =>
		serverReadKey(resource),
	);
}

/**
 * The entitlement read as a query a route guard can ensure. It is the hook's own query
 * definition (key, retry and network policy), so guard and page share one answer.
 */
export function entitlementsServerRead(
	runtime: RuntimeClient,
	accountId: string,
) {
	return serverReadQuery(
		BILLING_SERVER_READS.entitlements,
		runtime,
		accountId,
		readEntitlements,
	);
}

/** Byte counts arrive as canonical decimal strings; `null` is unlimited. */
export function billingBytes(value: string): bigint;
export function billingBytes(value: string | null): bigint | null;
export function billingBytes(value: string | null): bigint | null {
	return value === null ? null : BigInt(value);
}
