-- The IDs of an Item's authors are part of its encryption context and of the Sync history that
-- other Members still have to read. They stay as they are when the User deletes the Account.
ALTER TABLE vault DROP CONSTRAINT vault_created_by_id_user_id_fk;
ALTER TABLE item DROP CONSTRAINT item_last_modified_by_user_id_fk;
ALTER TABLE item DROP CONSTRAINT item_encrypted_by_user_id_user_id_fk;
ALTER TABLE item_attachment DROP CONSTRAINT item_attachment_uploaded_by_user_id_fk;
ALTER TABLE sync_event DROP CONSTRAINT sync_event_user_id_user_id_fk;
