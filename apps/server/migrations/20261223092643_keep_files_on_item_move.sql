-- The Vault a file was uploaded in is part of the encryption context of its content. A Move changes
-- `vault_id` and keeps the stored object, so this value stays. It has no foreign key, because the
-- file outlives that Vault.
ALTER TABLE item_attachment ADD COLUMN blob_vault_id text;
UPDATE item_attachment SET blob_vault_id = vault_id;
ALTER TABLE item_attachment ALTER COLUMN blob_vault_id SET NOT NULL;

-- A Move no longer uploads files again. Copies that wait for an unfinished Move, and originals of a
-- finished one, still have to be deleted from storage.
INSERT INTO stored_object_cleanup (object_key)
SELECT storage_key FROM attachment_move_staging
UNION
SELECT storage_key FROM attachment_move_cleanup
ON CONFLICT DO NOTHING;
DROP TABLE attachment_move_staging;
DROP TABLE attachment_move_manifest;
DROP TABLE attachment_move_cleanup;
DROP TABLE attachment_move_staging_generation;
DROP FUNCTION enqueue_deleted_attachment_move_staging();
