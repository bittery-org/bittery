-- An entry belongs to the Team in which it happened and names the person as they were called then. Both stay when the
-- person leaves or deletes the Account, so neither is a foreign key.
ALTER TABLE audit_log
	ADD COLUMN team_id text,
	ADD COLUMN user_name text;
CREATE INDEX audit_log_team_id_idx ON audit_log (team_id, created_at DESC);
CREATE INDEX audit_log_entity_id_idx ON audit_log (entity_id);

-- The Team that had the Vault when somebody opened the link. Empty for a personal Vault.
ALTER TABLE share_access_log ADD COLUMN team_id text;
CREATE INDEX share_access_log_team_id_idx ON share_access_log (team_id, accessed_at DESC);

-- Every link ends when its maker loses the Item. The Team still reads who opened it, also after the Account is gone.
ALTER TABLE share_link DROP CONSTRAINT share_link_created_by_id_fkey;
