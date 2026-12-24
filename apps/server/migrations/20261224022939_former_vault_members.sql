-- Who lost access to a Vault that others still use, with the name of that moment. No foreign key to the
-- User: the entry outlives a deleted Account, for a year at most.
CREATE TABLE vault_former_member (
    vault_id text NOT NULL REFERENCES vault(id) ON DELETE CASCADE,
    user_id text NOT NULL,
    name text NOT NULL,
    access_ended_at timestamptz NOT NULL,
    PRIMARY KEY (vault_id, user_id)
);

-- An Item may come into its Vault long after it was made. The clock instead of the start of the
-- transaction, so that both dates follow the order in which the changes were written.
ALTER TABLE item ADD COLUMN in_vault_since timestamptz NOT NULL DEFAULT clock_timestamp();
UPDATE item SET in_vault_since = created_at;
