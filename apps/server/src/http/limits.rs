//! Limits that several places need. Every limit in the contract is the one that the Server enforces.
//!
//! utoipa takes only a literal for `max_length`, `max_items`, `minimum`, `maximum` and `default`. So
//! `limits_tests.rs` reads the generated document and compares each number in it with a constant.

/// Maximum ciphertext bytes for one encrypted item payload.
pub const ITEM_CIPHERTEXT_BYTES: u64 = 1_048_576;

/// Maximum total bytes for one bulk import request.
pub const BULK_IMPORT_BYTES: u64 = 16_777_216;

/// Maximum items in one bulk import request.
pub const BULK_IMPORT_ITEMS: u16 = 200;

/// The largest file that an Item can have. The clients read it from the contract.
pub const FILE_BYTES: i32 = 104_857_600;

/// Page size used when a request omits `limit`.
pub const DEFAULT_PAGE_SIZE: u16 = 100;

/// Largest page size a cursor-paginated collection will serve.
pub const MAX_PAGE_SIZE: u16 = 500;

/// Maximum bytes for a wrapped vault key, matching
/// [`ENCRYPTED_VAULT_KEY_MAX_BYTES`](crate::domains::vaults::key::ENCRYPTED_VAULT_KEY_MAX_BYTES).
pub const ENCRYPTED_VAULT_KEY_BYTES: usize =
    crate::domains::vaults::key::ENCRYPTED_VAULT_KEY_MAX_BYTES;

/// The name that a browser extension has among the devices of a User.
pub const CLIENT_ID_MAX_BYTES: usize = 128;

/// What a browser says about itself. The log of a Team keeps no more of it either.
pub const USER_AGENT_MAX_BYTES: usize = 512;

/// Largest audit page a request may ask for, matching
/// [`MAX_LIMIT`](crate::domains::teams::audit::MAX_LIMIT).
pub const MAX_AUDIT_EVENTS: u16 = crate::domains::teams::audit::MAX_LIMIT as u16;

/// Maximum bytes in an audit search term.
pub const MAX_AUDIT_SEARCH_BYTES: usize = 200;

#[cfg(test)]
#[path = "limits_tests.rs"]
mod tests;
