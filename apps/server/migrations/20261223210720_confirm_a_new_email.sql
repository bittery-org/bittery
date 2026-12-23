-- One table for every code that proves an address. A code belongs to its purpose, to the share link or
-- the User it was made for, and to one address. The old ones lived for 15 minutes.
CREATE TABLE verification_code (
    id text PRIMARY KEY,
    purpose text NOT NULL CHECK (purpose IN ('recovery', 'share_email', 'email_change')),
    share_link_id text REFERENCES share_link(id) ON DELETE CASCADE,
    user_id text REFERENCES "user"(id) ON DELETE CASCADE,
    email text NOT NULL,
    code_hash text NOT NULL,
    attempts integer NOT NULL DEFAULT 0,
    max_attempts integer NOT NULL DEFAULT 5,
    expires_at timestamptz NOT NULL,
    created_at timestamptz NOT NULL DEFAULT now(),
    used_at timestamptz,
    CHECK ((share_link_id IS NOT NULL) = (purpose = 'share_email')),
    CHECK ((user_id IS NOT NULL) = (purpose = 'email_change'))
);
CREATE INDEX verification_code_email_idx ON verification_code (email);
CREATE INDEX verification_code_share_link_id_idx ON verification_code (share_link_id);
CREATE INDEX verification_code_user_id_idx ON verification_code (user_id);
DROP TABLE recovery_verification;
DROP TABLE share_email_verification;
