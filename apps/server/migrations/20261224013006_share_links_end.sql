-- Whoever shares decides for each link whether the page behind it shows the name of their Account.
ALTER TABLE share_link ADD COLUMN shows_sender boolean NOT NULL DEFAULT false;

-- The content of a link lasts as long as the link. The constraint holds every writer that ends one to
-- that. The token goes 30 days later, and the row stays for the access log.
ALTER TABLE share_link
    ADD COLUMN ended_at timestamptz,
    ALTER COLUMN token_hash DROP NOT NULL,
    ALTER COLUMN encrypted_item_data DROP NOT NULL,
    ALTER COLUMN encryption_iv DROP NOT NULL,
    ALTER COLUMN encrypted_share_key DROP NOT NULL,
    ALTER COLUMN share_key_iv DROP NOT NULL;
UPDATE share_link
SET ended_at = now(), encrypted_item_data = NULL, encryption_iv = NULL, encrypted_share_key = NULL,
    share_key_iv = NULL
WHERE status <> 'active';
ALTER TABLE share_link ADD CONSTRAINT share_link_content_ends_with_link CHECK (
    CASE WHEN status = 'active'
        THEN ended_at IS NULL AND token_hash IS NOT NULL
            AND num_nulls(encrypted_item_data, encryption_iv, encrypted_share_key, share_key_iv) = 0
        ELSE ended_at IS NOT NULL
            AND num_nonnulls(encrypted_item_data, encryption_iv, encrypted_share_key, share_key_iv) = 0
    END
);
