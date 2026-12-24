-- An Invitation names Vaults and carries no keys. A manager gives access once the person is here.
ALTER TABLE team_invitation DROP COLUMN pending_vault_keys;
