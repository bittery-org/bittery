/**
 * Host presentation derived from Runtime data. Pure: no React, no subscription of its own.
 * RuntimeClient and generated projections retain all Account authority.
 */

export { observeAccountDeparture } from "./account-departure";
export {
	deriveAccountIdentity,
	deriveActiveAccountDisplayIdentity,
} from "./account-identity";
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
export * from "./items";
export {
	deriveServerReadState,
	isConnectionRequired,
	type ServerReadState,
	serverReadKey,
	serverReadQuery,
} from "./server-read";
export { settledRuntimeSession } from "./session";
export type { VaultOption } from "./vault-option";
