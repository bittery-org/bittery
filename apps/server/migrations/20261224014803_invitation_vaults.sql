-- Vaults that somebody shall get once they have accepted their Invitation. It is a wish without keys,
-- and it counts only as long as whoever made it manages the Vault.
CREATE TABLE team_invitation_vault (
    invitation_id text NOT NULL REFERENCES team_invitation(id) ON DELETE CASCADE,
    vault_id text NOT NULL REFERENCES vault(id) ON DELETE CASCADE,
    role vault_role NOT NULL CHECK (role <> 'owner'),
    requested_by_id text NOT NULL REFERENCES "user"(id) ON DELETE CASCADE,
    PRIMARY KEY (invitation_id, vault_id)
);
CREATE INDEX team_invitation_vault_vault_id_idx ON team_invitation_vault (vault_id);

-- These Vaults then wait for one of their managers, together with those whose key was replaced between
-- the Invitation and its acceptance.
ALTER TABLE vault_access_skipped RENAME TO vault_access_waiting;
ALTER INDEX vault_access_skipped_user_id_idx RENAME TO vault_access_waiting_user_id_idx;
ALTER TABLE vault_access_waiting ADD COLUMN role vault_role NOT NULL DEFAULT 'member' CHECK (role <> 'owner');
ALTER TABLE vault_access_waiting ALTER COLUMN role DROP DEFAULT;
