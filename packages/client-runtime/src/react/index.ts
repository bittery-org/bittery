/**
 * The React entrypoint. Its Runtime bindings hold one subscription primitive and no
 * lifecycle of their own: no `useEffect`, no timers, no ownership of durable work. Component
 * lifetime decides what is rendered, never what the Runtime is doing.
 *
 * `./presentation` composes those bindings into host presentation state. An effect there
 * may retire a UI selection or abort the caller's own pending request when the component
 * or the Account goes away; it never starts, keeps or owns Runtime work.
 */

export {
	RuntimeProvider,
	type RuntimeProviderProps,
	useRuntimeClient,
} from "./context";
export {
	useCreateVault,
	useRuntimeItems,
	useRuntimeOperations,
	useRuntimeSession,
	useRuntimeTravelMode,
	useRuntimeWritableVaults,
} from "./hooks";
export { useAccountPresentationState } from "./presentation/use-account-presentation-state";
export { useAvailableTags } from "./presentation/use-available-tags";
export {
	useItemCounts,
	type VaultItemCounts,
} from "./presentation/use-item-counts";
export { useItemListFilters } from "./presentation/use-item-list-filters";
export { useRuntimeAccountIdentity } from "./presentation/use-runtime-account-identity";
export { useRuntimeCurrentUser } from "./presentation/use-runtime-current-user";
export {
	DEVICE_SESSIONS_RESOURCE,
	useRuntimeDeviceSessionCommands,
	useRuntimeDeviceSessions,
} from "./presentation/use-runtime-device-sessions";
export {
	useRuntimeDismissWaitingVault,
	useRuntimeGiveAccess,
	useRuntimeKeyWords,
} from "./presentation/use-runtime-give-access";
export { useRuntimeItemsView } from "./presentation/use-runtime-items-view";
export { useRuntimeMutation } from "./presentation/use-runtime-mutation";
export {
	OWN_SHARE_LINKS_RESOURCE,
	useRuntimeOwnShareLinks,
	useRuntimeRevokeShareLink,
} from "./presentation/use-runtime-own-share-links";
export {
	type RuntimeServerCommandOptions,
	useRuntimeServerCommand,
} from "./presentation/use-runtime-server-command";
export {
	type ServerReadOptions,
	type ServerReadResult,
	useRuntimeServerRead,
} from "./presentation/use-runtime-server-read";
export {
	useRuntimeAuditLog,
	useRuntimeRemoveTeamMember,
	useRuntimeRemoveVaultMember,
	useRuntimeServerAddress,
	useRuntimeSetShareLinksOpen,
	useRuntimeSetTeamImage,
	useRuntimeTeamAdmin,
	useRuntimeTeamMemberAccess,
	useRuntimeUpdateTeam,
	useRuntimeUpdateTeamMemberRole,
	useRuntimeUpdateVaultMemberRole,
} from "./presentation/use-runtime-team-admin";
export { useRuntimeStore } from "./use-runtime-store";
