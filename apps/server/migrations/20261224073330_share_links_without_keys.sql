-- The key of a share link is only in the link. Dropping the columns drops the constraint that names them.
ALTER TABLE share_link DROP COLUMN encrypted_share_key, DROP COLUMN share_key_iv;
ALTER TABLE share_link ADD CONSTRAINT share_link_content_ends_with_link CHECK (
    CASE WHEN status = 'active'
        THEN ended_at IS NULL AND token_hash IS NOT NULL
            AND num_nulls(encrypted_item_data, encryption_iv) = 0
        ELSE ended_at IS NOT NULL
            AND num_nonnulls(encrypted_item_data, encryption_iv) = 0
    END
);
