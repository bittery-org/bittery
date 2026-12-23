-- Only the removed cross-Account Move reserved an upload under an Attachment ID of its own choice.
DROP TRIGGER delete_ordinary_attachment_reservations ON "user";
DROP TRIGGER delete_ordinary_attachment_reservations ON item;
DROP TRIGGER delete_ordinary_attachment_reservations ON vault;
DROP TRIGGER delete_ordinary_attachment_reservations ON team;
DROP FUNCTION delete_ordinary_attachment_reservations_before_parent();

DELETE FROM pending_attachment_upload WHERE durable_request_fingerprint IS NOT NULL;

DROP INDEX pending_attachment_upload_durable_cleanup_due;
ALTER TABLE pending_attachment_upload
    DROP CONSTRAINT pending_attachment_upload_durable_evidence,
    DROP COLUMN durable_request_fingerprint,
    DROP COLUMN ciphertext_sha256,
    DROP COLUMN durable_created_by,
    DROP COLUMN durable_item_id,
    DROP COLUMN durable_vault_id,
    DROP COLUMN durable_team_id,
    DROP COLUMN next_cleanup_at,
    DROP COLUMN cleanup_attempt_id,
    ALTER COLUMN created_by SET NOT NULL,
    ALTER COLUMN item_id SET NOT NULL,
    ALTER COLUMN vault_id SET NOT NULL,
    ALTER COLUMN team_id SET NOT NULL,
    DROP CONSTRAINT pending_attachment_upload_created_by_user_id_fk,
    DROP CONSTRAINT pending_attachment_upload_item_id_item_id_fk,
    DROP CONSTRAINT pending_attachment_upload_vault_id_vault_id_fk,
    DROP CONSTRAINT pending_attachment_upload_team_id_team_id_fk,
    ADD CONSTRAINT pending_attachment_upload_created_by_user_id_fk
        FOREIGN KEY (created_by) REFERENCES "user"(id) ON DELETE CASCADE,
    ADD CONSTRAINT pending_attachment_upload_item_id_item_id_fk
        FOREIGN KEY (item_id) REFERENCES item(id) ON DELETE CASCADE,
    ADD CONSTRAINT pending_attachment_upload_vault_id_vault_id_fk
        FOREIGN KEY (vault_id) REFERENCES vault(id) ON DELETE CASCADE,
    ADD CONSTRAINT pending_attachment_upload_team_id_team_id_fk
        FOREIGN KEY (team_id) REFERENCES team(id) ON DELETE CASCADE;
