-- Stored files to delete. An entry outlives the Account, Team, Vault or Item, so no foreign key may
-- remove it. A picture is listed before its upload and taken off by the change that uses it.
CREATE TABLE stored_object_cleanup (
    object_key text PRIMARY KEY,
    due_at timestamptz NOT NULL DEFAULT now(),
    last_attempted_at timestamptz
);
CREATE INDEX stored_object_cleanup_order_idx
    ON stored_object_cleanup (last_attempted_at NULLS FIRST, due_at);

-- Triggers see every way a row disappears, also the cascades from a Vault or an Account.
-- Arguments: the column with the key and, optionally, the column that says when the file is due.
CREATE FUNCTION queue_stored_object_cleanup() RETURNS trigger LANGUAGE plpgsql AS $$
DECLARE
    old_row jsonb := to_jsonb(OLD);
BEGIN
    IF old_row ->> TG_ARGV[0] IS NOT NULL THEN
        INSERT INTO stored_object_cleanup (object_key, due_at)
        VALUES (old_row ->> TG_ARGV[0], COALESCE((old_row ->> TG_ARGV[1])::timestamptz, now()))
        ON CONFLICT DO NOTHING;
    END IF;
    RETURN NULL;
END;
$$;
CREATE TRIGGER queue_stored_object_cleanup AFTER DELETE ON item_attachment
    FOR EACH ROW EXECUTE FUNCTION queue_stored_object_cleanup('storage_key');
CREATE TRIGGER queue_stored_object_cleanup AFTER DELETE ON vault
    FOR EACH ROW EXECUTE FUNCTION queue_stored_object_cleanup('image_key');
CREATE TRIGGER queue_replaced_image_cleanup AFTER UPDATE OF image_key ON vault
    FOR EACH ROW WHEN (OLD.image_key IS DISTINCT FROM NEW.image_key)
    EXECUTE FUNCTION queue_stored_object_cleanup('image_key');
CREATE TRIGGER queue_stored_object_cleanup AFTER DELETE ON team
    FOR EACH ROW EXECUTE FUNCTION queue_stored_object_cleanup('image_key');
CREATE TRIGGER queue_replaced_image_cleanup AFTER UPDATE OF image_key ON team
    FOR EACH ROW WHEN (OLD.image_key IS DISTINCT FROM NEW.image_key)
    EXECUTE FUNCTION queue_stored_object_cleanup('image_key');
-- An upload that was never registered. Its URL may still be used until the reservation expires.
CREATE TRIGGER queue_stored_object_cleanup AFTER DELETE ON pending_attachment_upload
    FOR EACH ROW WHEN (OLD.durable_request_fingerprint IS NULL AND OLD.consumed_at IS NULL)
    EXECUTE FUNCTION queue_stored_object_cleanup('storage_key', 'expires_at');
