-- What a person has uploaded counts until the file is really gone. So the list of files to delete says whose
-- it was and how large. A picture has no size here, because none counts.
ALTER TABLE stored_object_cleanup
	ADD COLUMN uploaded_by text,
	-- Before it was encrypted, like the size of an Attachment.
	ADD COLUMN file_size integer;
CREATE INDEX stored_object_cleanup_uploaded_by_idx ON stored_object_cleanup (uploaded_by);
CREATE INDEX item_attachment_uploaded_by_idx ON item_attachment (uploaded_by);

-- The same as before, with the person and the size. Only the rows of Attachments and their uploads have them.
CREATE OR REPLACE FUNCTION queue_stored_object_cleanup() RETURNS trigger
	LANGUAGE plpgsql
	AS $$
DECLARE
    old_row jsonb := to_jsonb(OLD);
BEGIN
    IF old_row ->> TG_ARGV[0] IS NOT NULL THEN
        INSERT INTO stored_object_cleanup (object_key, due_at, uploaded_by, file_size)
        VALUES (
            old_row ->> TG_ARGV[0],
            COALESCE((old_row ->> TG_ARGV[1])::timestamptz, now()),
            COALESCE(old_row ->> 'uploaded_by', old_row ->> 'created_by'),
            (old_row ->> 'file_size')::integer
        )
        ON CONFLICT DO NOTHING;
    END IF;
    RETURN NULL;
END;
$$;
