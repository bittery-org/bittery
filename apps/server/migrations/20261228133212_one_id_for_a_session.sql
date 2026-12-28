-- A Session has one random ID for its whole life. The digest of its token stands beside it, because every renewal
-- replaces that one. Whoever is signed in enters the master password once more.
DELETE FROM session;
ALTER TABLE session ADD COLUMN token_hash text NOT NULL UNIQUE;
ALTER TABLE session RENAME COLUMN replaced_id TO replaced_token_hash;
ALTER TABLE session RENAME COLUMN replaced_id_expires_at TO replaced_token_expires_at;
ALTER INDEX session_replaced_id_idx RENAME TO session_replaced_token_hash_idx;
-- Every change of the credentials brings its own proof of the master password.
ALTER TABLE session DROP COLUMN password_proved_at;

-- The Server calculates it from its own secret, so a copy of the database does not have it.
DELETE FROM login_attempt;
ALTER TABLE login_attempt DROP COLUMN server_ephemeral_secret;
