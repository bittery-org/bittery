/**
 * Host presentation derived from Runtime data. Pure: no React, no subscription of its own.
 * RuntimeClient and generated projections retain all Account authority.
 */

export { observeAccountDeparture } from "./account-departure";
export {
	deriveAccountIdentity,
	deriveActiveAccountDisplayIdentity,
} from "./account-identity";
export { mayHaveBeenApplied } from "./account-setup";
export {
	BILLING_SERVER_READS,
	billingBytes,
	billingServerReadKeys,
	entitlementsServerRead,
} from "./billing";
export {
	CURRENT_USER_RESOURCE,
	currentUserQuery,
	readCurrentUser,
} from "./current-user";
export {
	type DashboardStats,
	type DashboardVault,
	dashboardTeamCount,
	deriveDashboardStats,
	deriveDashboardVaults,
} from "./dashboard-stats";
export { errorText, isCancelled } from "./error-text";
export * from "./items";
export {
	deriveServerReadState,
	isConnectionRequired,
	type ServerReadState,
	serverReadKey,
	serverReadQuery,
} from "./server-read";
export { settledRuntimeSession } from "./session";
export {
	AUDIT_LOG_MAX_EVENTS,
	AUDIT_LOG_MAX_SEARCH_BYTES,
	AUDIT_LOG_PAGE_SIZE,
	type AuditLogFilters,
	canLoadMoreAuditEvents,
	deriveAuditLogQuery,
	readAuditLog,
	readTeamAdmin,
	readTeamMemberAccess,
	TEAM_ADMIN_SERVER_READS,
	teamAdminServerReadKeys,
} from "./team-admin";
export { unsavedChangeText, unsavedReason } from "./unsaved-changes";
export type { VaultOption } from "./vault-option";
