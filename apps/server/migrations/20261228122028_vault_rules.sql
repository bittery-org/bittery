-- Somebody is in a Vault once, and one person owns it. A Vault belongs to a Team exactly if it is shared.
ALTER TABLE vault_key ADD CONSTRAINT vault_key_once_for_each_person UNIQUE (vault_id, user_id);
DROP INDEX vault_key_vault_id_idx;
CREATE UNIQUE INDEX vault_key_one_owner ON vault_key (vault_id) WHERE role = 'owner';
ALTER TABLE vault ADD CONSTRAINT vault_team_with_type CHECK ((type = 'team') = (team_id IS NOT NULL));
