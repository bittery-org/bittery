-- Content sealed under a replaced Vault key is refused for good, so the client can seal it again.
ALTER TYPE public.operation_rejection_code ADD VALUE 'vault_key_superseded';

-- Wrapped keys in an Invitation name the version of the key now. One without it cannot be checked.
UPDATE team_invitation SET pending_vault_keys = NULL;

-- Somebody joined without a Vault, because its key had been replaced after the Invitation was sent.
-- Managers of the Vault see it until they add the person.
CREATE TABLE vault_access_skipped (
    vault_id text NOT NULL REFERENCES vault(id) ON DELETE CASCADE,
    user_id text NOT NULL REFERENCES "user"(id) ON DELETE CASCADE,
    PRIMARY KEY (vault_id, user_id)
);
CREATE INDEX vault_access_skipped_user_id_idx ON vault_access_skipped (user_id);
