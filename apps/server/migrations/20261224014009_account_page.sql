-- What the settings say about the credentials of an Account, to its owner only. The kit counts as
-- checked until one of the keys on it changes.
ALTER TABLE "user"
    ADD COLUMN password_changed_at timestamptz NOT NULL DEFAULT now(),
    ADD COLUMN recovery_key_created_at timestamptz,
    ADD COLUMN kit_checked_at timestamptz;
UPDATE "user"
SET password_changed_at = created_at,
    recovery_key_created_at = CASE WHEN encrypted_master_key IS NOT NULL THEN created_at END;
