import type { components } from "./generated/schema.ts";

/**
 * Closed sets. Each is a Rust enum in `apps/server/src/db/enums.rs` that reaches OpenAPI as a string
 * enum (ADR 0012). Nothing downstream may restate them.
 */
export type ItemCategory = components["schemas"]["ItemCategory"];
export type VaultRole = components["schemas"]["VaultRole"];
