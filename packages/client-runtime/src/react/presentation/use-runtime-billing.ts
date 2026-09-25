import {
	BILLING_SERVER_READS,
	readAttachmentUsage,
	readBillingStatus,
	readEntitlements,
} from "../../presentation/billing";
import { useRuntimeServerRead } from "./use-runtime-server-read";

/**
 * The unlocked Account's plan, entitlements and limits. Online-only: when this is not `ready`
 * a gated feature is unavailable, never assumed allowed or denied.
 */
export function useRuntimeEntitlements() {
	return useRuntimeServerRead(
		BILLING_SERVER_READS.entitlements,
		readEntitlements,
	);
}

/** The subscription shown on the Billing page. Online-only. */
export function useRuntimeBillingStatus() {
	return useRuntimeServerRead(BILLING_SERVER_READS.status, readBillingStatus);
}

/** Committed Attachment storage against the plan quota. Online-only. */
export function useRuntimeAttachmentUsage() {
	return useRuntimeServerRead(
		BILLING_SERVER_READS.attachmentUsage,
		readAttachmentUsage,
	);
}
