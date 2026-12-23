/* eslint-disable */
/* This file is generated. Do not edit. */

/**
 * This control contract is available only to trusted native compositions.
 */
export type NativeAuthorityRequest = ({
extensionId: string
transportId: string
type: "attachSource"
} | {
channelId: string
type: "sourceSnapshot"
} | {
source: NativeAuthoritySnapshot
transportId: string
type: "attachDesktop"
} | {
channelId: string
insecureTransportConfirmed?: boolean
sourceAccount: string
type: "prepareImportForSource"
} | {
challenge: NativeImportChallenge
type: "export"
} | {
challenge: NativeImportChallenge
promptMessage: string
type: "exportWithBiometric"
} | {
reply: NativeTransferReply
type: "completeImport"
} | {
channelId: string
source: NativeAuthoritySnapshot
type: "applyAuthority"
} | {
channelId: string
type: "retireChannel"
})
export type NativeAuthorityResponse = ({
snapshot: NativeAuthoritySnapshot
type: "source"
} | {
channelId: string
type: "attached"
} | {
challenge: NativeImportChallenge
type: "prepared"
} | {
reply: NativeTransferReply
type: "exported"
} | {
failure: BiometricFailure
type: "biometricRefused"
} | {
type: "applied"
})
export type BiometricFailure = ("unavailable" | "notEnrolled" | "notEnabled" | "passwordRequired" | "cancelled" | "failed" | "lockedOut" | "accountChanged" | "travelUnverified" | "storageUnavailable")

export interface NativeAuthorityContract {
request: NativeAuthorityRequest
response: NativeAuthorityResponse
}
export interface NativeAuthoritySnapshot {
accounts: NativeAccountAuthority[]
channelId: string
extensionId: string
ownerId: string
sequence: string
transportId: string
version: number
}
export interface NativeAccountAuthority {
/**
 * Derived capability readiness; this does not change Desktop Account lock state.
 */
keyAuthorizationAvailable: boolean
scope: NativeAccountScope
unlocked: boolean
}
export interface NativeAccountScope {
accountId: string
incarnation: string
lockEpoch: string
serverUrl: string
userId: string
}
export interface NativeImportChallenge {
challengeId: string
destination: NativeAccountScope
destinationChannel: string
destinationInsecureTransportConfirmed: boolean
destinationOwner: string
destinationTransport: string
extensionId: string
newDestination: boolean
source: NativeAccountScope
sourceChannel: string
sourceOwner: string
sourceTransport: string
version: number
}
export interface NativeTransferReply {
challenge: NativeImportChallenge
material: string
profile: NativeAccountProfile
travelEvidence: NativeTravelEvidence
}
/**
 * Presentation and pinned derivation policy; this carries no new login secret.
 */
export interface NativeAccountProfile {
addedAtMs: string
email: string
lastActiveAtMs: string
name: string
pinnedKdfProfile: KdfProfile
secretKeyHint: string
teamAvatarUrl?: (string | null)
teamName?: (string | null)
}
export interface KdfProfile {
algorithm: string
iterations: number
schemaVersion: number
}
/**
 * Nonsecret source policy evidence accompanies, but does not change, encrypted transfer material.
 */
export interface NativeTravelEvidence {
enabled: boolean
hiddenVaultIds: string[]
serverEnabledAtMs: (string | null)
serverUpdatedAtMs: (string | null)
verifiedAtMs: (string | null)
}
