# Server domains own their SQL

Keep each business rule close to the query and transaction that enforce it. A separate
repository layer used to pass the same arguments through another interface, making it harder
to see which checks and writes belonged together.

Queries specific to a domain live in [that domain](../../apps/server/src/domains), for example
[vault access](../../apps/server/src/domains/vaults/access.rs) and
[sync records](../../apps/server/src/domains/sync/records.rs). Shared database concerns such as
[audit events and sync ordering](../../apps/server/src/db/events.rs) live in the database module.
[HTTP handlers](0011-axum-rest-openapi-replaces-qubit.md) translate requests and responses.

Use PostgreSQL to test transaction behavior. The [server test helpers](../../apps/server/src/test_support.rs)
provide isolated databases through `with_raw_test_db` and a configured HTTP app through
`with_api_test_app`. A mock repository would miss the database behavior these tests exercise.
