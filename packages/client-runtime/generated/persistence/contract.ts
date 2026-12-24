/* eslint-disable */
/* This file is generated. Do not edit. */

export type ReplicaPersistenceRequest = ({
accountId: string
type: "load"
} | {
accountId: string
type: "loadHead"
} | {
commit: ReplicaCommit
type: "commit"
} | {
accountId: string
type: "deleteAccount"
} | {
type: "wipeDevice"
})
export type RowKind = ("vault" | "item" | "operation" | "deviceNotes")
export type ReplicaPersistenceResponse = ({
head: (StoredHead | null)
rows: StoredRow[]
type: "loaded"
} | {
head: (StoredHead | null)
type: "loadedHead"
} | {
applied: boolean
type: "committed"
} | {
type: "deleted"
})

export interface ReplicaPersistenceContract {
request: ReplicaPersistenceRequest
response: ReplicaPersistenceResponse
}
export interface ReplicaCommit {
accountId: string
delete: RowKey[]
/**
 * `null` expects that the Account has no head yet.
 */
expectedMark: (string | null)
head: StoredHead
put: StoredRow[]
}
export interface RowKey {
id: string
kind: RowKind
}
/**
 * The mark changes with every commit. Whoever wants to write names the one they have seen.
 */
export interface StoredHead {
mark: string
payload: string
}
export interface StoredRow {
id: string
kind: RowKind
payload: string
}
