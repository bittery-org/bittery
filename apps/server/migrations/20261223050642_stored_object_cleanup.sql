-- Stored files whose last reference is gone, no longer only Vault images. An entry outlives the
-- Account, Vault or Item, so no foreign key may remove it.
ALTER TABLE vault_image_cleanup RENAME TO stored_object_cleanup;
ALTER INDEX vault_image_cleanup_pending_idx RENAME TO stored_object_cleanup_pending_idx;

-- Triggers see every way a row disappears, also the cascades from a Vault or an Account.
CREATE FUNCTION queue_stored_object_cleanup() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
    INSERT INTO stored_object_cleanup (object_key)
    SELECT object_key FROM (SELECT to_jsonb(OLD) ->> TG_ARGV[0] AS object_key) deleted
    WHERE object_key IS NOT NULL
    ON CONFLICT DO NOTHING;
    RETURN NULL;
END;
$$;
CREATE TRIGGER queue_stored_object_cleanup AFTER DELETE ON item_attachment
    FOR EACH ROW EXECUTE FUNCTION queue_stored_object_cleanup('storage_key');
CREATE TRIGGER queue_stored_object_cleanup AFTER DELETE ON vault
    FOR EACH ROW EXECUTE FUNCTION queue_stored_object_cleanup('image_key');
-- Staging removes its own objects. Only the cascade from a deleted Account needs the queue.
CREATE TRIGGER queue_stored_object_cleanup AFTER DELETE ON vault_image_staging
    FOR EACH ROW WHEN (pg_trigger_depth() > 0)
    EXECUTE FUNCTION queue_stored_object_cleanup('object_key');
