-- A link is for everybody who has it, or for one address. So the address is a part of the link.
ALTER TABLE share_link ADD COLUMN allowed_email text;
UPDATE share_link SET allowed_email = (
    SELECT email FROM share_link_allowed_email WHERE share_link_id = share_link.id ORDER BY created_at, id LIMIT 1
) WHERE access_mode = 'email-restricted';
-- Nobody could open a link for no address.
DELETE FROM share_link WHERE access_mode = 'email-restricted' AND allowed_email IS NULL;
ALTER TABLE share_link ADD CONSTRAINT share_link_allowed_email_with_mode
    CHECK ((access_mode = 'email-restricted') = (allowed_email IS NOT NULL));
DROP TABLE share_link_allowed_email;
