-- Everything the Server keeps.
--
-- The Server cannot read what is `encrypted_…`. Of a secret that is handed to somebody, such as a Session
-- token, a code or a share link, it keeps only the SHA-256 (ADR 0003).
--
-- An ID that has no foreign key is meant to outlive what it names. A comment says why.

-- ---------------------------------------------------------------------------
-- People and Teams
-- ---------------------------------------------------------------------------

CREATE TYPE team_type AS ENUM ('personal', 'organization');
CREATE TYPE team_role AS ENUM ('owner', 'admin', 'member');

CREATE TABLE "user" (
	id text PRIMARY KEY,
	name text NOT NULL,
	email text NOT NULL UNIQUE,
	email_verified boolean NOT NULL DEFAULT false,

	-- The sign-in, and how the master password becomes a key. The Server takes this one profile only.
	srp_salt text NOT NULL,
	srp_verifier text NOT NULL,
	kdf_algorithm text NOT NULL CONSTRAINT user_kdf_algorithm_current CHECK (kdf_algorithm = 'pbkdf2-sha256'),
	kdf_iterations integer NOT NULL CONSTRAINT user_kdf_iterations_current CHECK (kdf_iterations = 600000),
	kdf_schema_version integer NOT NULL CONSTRAINT user_kdf_schema_version_current CHECK (kdf_schema_version = 1),
	secret_key_hint text,
	password_changed_at timestamptz NOT NULL DEFAULT now(),

	-- Others encrypt Vault keys for this person with it.
	public_key text NOT NULL,
	encrypted_private_key text NOT NULL,

	-- The Recovery Key opens the master key. The proof is a value that only the Recovery Key gives, and a
	-- recovery has to bring it. All of it is empty while there is no Recovery Key.
	encrypted_master_key text,
	recovery_key_hint text,
	recovery_key_proof_hash text,
	recovery_key_created_at timestamptz,
	-- The Emergency Kit counts as checked until one of the keys on it changes.
	kit_checked_at timestamptz,

	team_id text,
	role team_role NOT NULL DEFAULT 'owner',
	-- Somebody can join a Team with an Account that exists already. The Team sees what they do from then on.
	team_joined_at timestamptz NOT NULL DEFAULT now(),
	-- Which Team invited the person who made this Account. Only that Team may lock it, and nobody can lock an
	-- Account that was there before.
	made_by_team_id text,

	created_at timestamptz NOT NULL DEFAULT now(),
	updated_at timestamptz NOT NULL DEFAULT now()
);

CREATE TABLE team (
	id text PRIMARY KEY,
	name text NOT NULL,
	owner_id text NOT NULL REFERENCES "user" ON DELETE CASCADE,
	type team_type NOT NULL DEFAULT 'personal',
	image_key text,
	created_at timestamptz NOT NULL DEFAULT now(),
	updated_at timestamptz NOT NULL DEFAULT now()
);

-- A Team has an owner and a User has a Team, so one of the two has to come later.
ALTER TABLE "user"
	ADD FOREIGN KEY (team_id) REFERENCES team ON DELETE RESTRICT,
	ADD FOREIGN KEY (made_by_team_id) REFERENCES team ON DELETE SET NULL;
CREATE INDEX user_team_id_idx ON "user" (team_id);

-- Whoever is in here gets no Session. It ends with its Team, because nobody else could undo it.
CREATE TABLE account_lock (
	user_id text PRIMARY KEY REFERENCES "user" ON DELETE CASCADE,
	team_id text NOT NULL REFERENCES team ON DELETE CASCADE,
	locked_by_name text NOT NULL,
	locked_at timestamptz NOT NULL DEFAULT now()
);
CREATE INDEX account_lock_team_id_idx ON account_lock (team_id);

-- What became of a request to delete an Account. A device that missed the answer asks again, and by then
-- neither the Session nor the User is there.
CREATE TABLE account_deletion_outcome (
	request_id uuid PRIMARY KEY,
	credential_proof bytea NOT NULL CHECK (octet_length(credential_proof) = 32),
	request_fingerprint bytea NOT NULL CHECK (octet_length(request_fingerprint) = 32),
	outcome text NOT NULL CHECK (outcome IN ('deleted', 'confirmationMismatch', 'accountDeletionBlocked')),
	created_at timestamptz NOT NULL DEFAULT now()
);
CREATE UNIQUE INDEX account_deletion_outcome_deleted_proof_unique ON account_deletion_outcome (credential_proof)
	WHERE outcome = 'deleted';

-- ---------------------------------------------------------------------------
-- Signing in
-- ---------------------------------------------------------------------------

CREATE TABLE login_attempt (
	id text PRIMARY KEY,
	-- Empty if there is no such Account. The answer does not say so.
	user_id text REFERENCES "user" ON DELETE CASCADE,
	normalized_email_hash text NOT NULL,
	client_public_key text NOT NULL,
	server_ephemeral_secret text NOT NULL,
	expires_at timestamptz NOT NULL,
	created_at timestamptz NOT NULL DEFAULT now()
);
CREATE INDEX login_attempt_user_id_idx ON login_attempt (user_id);
CREATE INDEX login_attempt_email_hash_idx ON login_attempt (normalized_email_hash);
CREATE INDEX login_attempt_expires_at_idx ON login_attempt (expires_at);

CREATE TABLE session (
	-- The hash of the token.
	id text PRIMARY KEY,
	user_id text NOT NULL REFERENCES "user" ON DELETE CASCADE,
	expires_at timestamptz NOT NULL,
	-- A renewal replaces the token. The replaced one stays valid for a moment, because the reply with the
	-- new one can get lost and other requests are still on their way with the old one.
	replaced_id text,
	replaced_id_expires_at timestamptz,
	-- When the User last proved the master password for this Session. Renewing it keeps the value, and empty
	-- means never. Such a Session cannot change the credentials.
	password_proved_at timestamptz,

	-- The device. Every tab of a browser has a Session of its own, and the list of devices shows one entry.
	client_id text,
	client_tab text,
	device_name text,
	platform text,
	browser_name text,
	browser_version text,
	os_name text,
	os_version text,
	ip_address text,

	last_active_at timestamptz NOT NULL DEFAULT now(),
	created_at timestamptz NOT NULL DEFAULT now()
);
CREATE INDEX session_user_id_idx ON session (user_id);
CREATE INDEX session_user_platform_client_id_idx ON session (user_id, platform, client_id);
CREATE INDEX session_expires_at_idx ON session (expires_at);
CREATE INDEX session_replaced_id_idx ON session (replaced_id) WHERE replaced_id IS NOT NULL;

-- Why somebody else ended a Session, for as long as it would have lasted. The device that comes back with
-- its token hears it and gives up what it has.
CREATE TABLE ended_session (
	token_id text PRIMARY KEY,
	reason text NOT NULL CHECK (reason IN ('signed_out', 'removed_from_team', 'account_deleted')),
	expires_at timestamptz NOT NULL
);
CREATE INDEX ended_session_expires_at_idx ON ended_session (expires_at);

CREATE TABLE rate_limit_state (
	scope text NOT NULL,
	key text NOT NULL,
	-- Requests in a window of time, or failures until a lock. A limit uses one of the two.
	count integer NOT NULL DEFAULT 0,
	window_start_at timestamptz,
	attempts integer NOT NULL DEFAULT 0,
	locked_until timestamptz,
	created_at timestamptz NOT NULL DEFAULT now(),
	updated_at timestamptz NOT NULL DEFAULT now(),
	PRIMARY KEY (scope, key)
);
CREATE INDEX rate_limit_state_locked_until_idx ON rate_limit_state (locked_until);
CREATE INDEX rate_limit_state_window_start_at_idx ON rate_limit_state (window_start_at);
CREATE INDEX rate_limit_state_updated_at_idx ON rate_limit_state (updated_at);

-- ---------------------------------------------------------------------------
-- Vaults
-- ---------------------------------------------------------------------------

CREATE TYPE vault_type AS ENUM ('personal', 'team');
-- From the highest role down. Queries sort by it.
CREATE TYPE vault_role AS ENUM ('owner', 'admin', 'member', 'read-only');
CREATE TYPE vault_color AS ENUM ('teal', 'blue', 'green', 'ochre', 'orange', 'red', 'pink', 'gray');

CREATE TABLE vault (
	id text PRIMARY KEY,
	name text NOT NULL,
	type vault_type NOT NULL DEFAULT 'personal',
	team_id text REFERENCES team ON DELETE RESTRICT,
	-- Who made it, also after their Account is gone.
	created_by_id text NOT NULL,
	icon text,
	color vault_color,
	short_form text CHECK (char_length(short_form) BETWEEN 2 AND 5),
	image_key text,
	-- Everything in the Vault is encrypted for one version of its key. Whoever loses access may have kept a
	-- copy, so the Vault is then due for a new one.
	key_version integer NOT NULL DEFAULT 1,
	key_rotation_due boolean NOT NULL DEFAULT false,
	created_at timestamptz NOT NULL DEFAULT now(),
	updated_at timestamptz NOT NULL DEFAULT now()
);

-- Who is in a Vault: the Vault key, encrypted for each person.
CREATE TABLE vault_key (
	id text PRIMARY KEY,
	vault_id text NOT NULL REFERENCES vault ON DELETE CASCADE,
	user_id text NOT NULL REFERENCES "user" ON DELETE CASCADE,
	encrypted_vault_key text NOT NULL,
	role vault_role NOT NULL DEFAULT 'member',
	created_at timestamptz NOT NULL DEFAULT now()
);
CREATE INDEX vault_key_vault_id_idx ON vault_key (vault_id);
CREATE INDEX vault_key_user_id_idx ON vault_key (user_id);

-- Who shall get a Vault. Only the device of one of its managers can encrypt the key for them.
CREATE TABLE vault_access_waiting (
	vault_id text NOT NULL REFERENCES vault ON DELETE CASCADE,
	user_id text NOT NULL REFERENCES "user" ON DELETE CASCADE,
	role vault_role NOT NULL CHECK (role <> 'owner'),
	PRIMARY KEY (vault_id, user_id)
);
CREATE INDEX vault_access_waiting_user_id_idx ON vault_access_waiting (user_id);

-- Who lost access to a Vault that others still use, with the name of that moment. No foreign key to the
-- User: the entry outlives a deleted Account, for a year at most.
CREATE TABLE vault_former_member (
	vault_id text NOT NULL REFERENCES vault ON DELETE CASCADE,
	user_id text NOT NULL,
	name text NOT NULL,
	access_ended_at timestamptz NOT NULL,
	PRIMARY KEY (vault_id, user_id)
);

-- Travel mode names the Vaults that stay. So a Vault that somebody shares during the journey does not
-- appear, and any number can go. A row is there as long as it is on.
CREATE TABLE user_travel_mode (
	user_id text PRIMARY KEY REFERENCES "user" ON DELETE CASCADE,
	staying_vault_ids text[] NOT NULL
);

-- Whether the User may be sent anything about this Vault. Without Travel mode everything stays.
CREATE FUNCTION stays_with(person text, vault text) RETURNS boolean
	LANGUAGE sql STABLE PARALLEL SAFE
	AS $$
		SELECT NOT EXISTS (
			SELECT 1 FROM "user_travel_mode" "travel"
			WHERE "travel"."user_id" = "person" AND NOT "vault" = ANY("travel"."staying_vault_ids")
		)
	$$;

-- ---------------------------------------------------------------------------
-- Items
-- ---------------------------------------------------------------------------

CREATE TYPE item_category AS ENUM ('login', 'secure-note', 'credit-card', 'identity', 'totp');

CREATE TABLE item (
	id text PRIMARY KEY,
	vault_id text NOT NULL REFERENCES vault ON DELETE CASCADE,
	category item_category NOT NULL DEFAULT 'login',
	encrypted_data text NOT NULL,
	encryption_iv text NOT NULL,
	encryption_algorithm text NOT NULL DEFAULT 'AES-GCM-AAD-V1',
	-- Part of the encryption context. They stay as they are when the User deletes the Account.
	encrypted_by_user_id text NOT NULL,
	encryption_version integer NOT NULL CONSTRAINT item_encryption_version_positive CHECK (encryption_version > 0),
	version integer NOT NULL DEFAULT 1,
	last_modified_by text NOT NULL,
	-- An Item may come into its Vault long after it was made. The clock instead of the start of the
	-- transaction, so that it follows the order in which the changes were written.
	in_vault_since timestamptz NOT NULL DEFAULT clock_timestamp(),
	created_at timestamptz NOT NULL DEFAULT now(),
	updated_at timestamptz NOT NULL DEFAULT now(),
	-- Since then the Item is in the Trash.
	deleted_at timestamptz
);
CREATE INDEX item_vault_id_idx ON item (vault_id);
CREATE INDEX item_deleted_at_idx ON item (deleted_at);

-- Which Items a User starred. Only this User sees it, and it does not change the Item.
CREATE TABLE item_favorite (
	user_id text NOT NULL REFERENCES "user" ON DELETE CASCADE,
	item_id text NOT NULL REFERENCES item ON DELETE CASCADE,
	PRIMARY KEY (user_id, item_id)
);
CREATE INDEX item_favorite_item_id_idx ON item_favorite (item_id);

CREATE TABLE item_attachment (
	id text PRIMARY KEY,
	item_id text NOT NULL REFERENCES item ON DELETE CASCADE,
	vault_id text NOT NULL REFERENCES vault ON DELETE CASCADE,
	-- The Vault a file was uploaded in is part of the encryption context of its content. A Move changes
	-- `vault_id` and keeps the stored object, so this value stays. It has no foreign key, because the file
	-- outlives that Vault.
	blob_vault_id text NOT NULL,
	storage_key text NOT NULL,
	-- Before it was encrypted.
	file_size integer NOT NULL,
	encrypted_attachment_key text NOT NULL,
	attachment_key_iv text NOT NULL,
	attachment_key_algorithm text NOT NULL,
	envelope_version integer NOT NULL DEFAULT 1,
	encrypted_name text NOT NULL,
	encryption_iv text NOT NULL,
	encrypted_content_type text NOT NULL,
	encrypted_content_type_iv text NOT NULL,
	encryption_algorithm text NOT NULL DEFAULT 'AES-GCM-AAD-V1',
	-- Part of the encryption context, like the authors of an Item.
	uploaded_by text NOT NULL,
	created_at timestamptz NOT NULL DEFAULT now()
);
CREATE INDEX item_attachment_item_id_idx ON item_attachment (item_id);
CREATE INDEX item_attachment_vault_id_idx ON item_attachment (vault_id);
CREATE INDEX item_attachment_storage_key_idx ON item_attachment (storage_key);

-- A file on its way. This row is the only proof of who uploads it, for which Item and of what size.
CREATE TABLE pending_attachment_upload (
	id text PRIMARY KEY,
	attachment_id text NOT NULL,
	created_by text NOT NULL REFERENCES "user" ON DELETE CASCADE,
	item_id text NOT NULL REFERENCES item ON DELETE CASCADE,
	vault_id text NOT NULL REFERENCES vault ON DELETE CASCADE,
	storage_key text NOT NULL UNIQUE,
	file_size integer NOT NULL,
	-- Encrypted.
	storage_size integer NOT NULL,
	expires_at timestamptz NOT NULL,
	consumed_at timestamptz,
	created_at timestamptz NOT NULL DEFAULT now()
);
CREATE UNIQUE INDEX pending_attachment_upload_attachment_id_unique ON pending_attachment_upload (attachment_id);
CREATE INDEX pending_attachment_upload_created_by_idx ON pending_attachment_upload (created_by);
CREATE INDEX pending_attachment_upload_item_id_idx ON pending_attachment_upload (item_id);
CREATE INDEX pending_attachment_upload_expires_at_idx ON pending_attachment_upload (expires_at);

-- ---------------------------------------------------------------------------
-- A new key for a Vault
-- ---------------------------------------------------------------------------

CREATE TYPE vault_key_rotation_manifest_kind AS ENUM ('member', 'item', 'attachment');

-- A plan replaces the key of one Vault. It lives for a day at most, and one that can no longer be used is
-- deleted.
CREATE TABLE vault_key_rotation_plan (
	id text PRIMARY KEY,
	vault_id text NOT NULL REFERENCES vault ON DELETE CASCADE,
	initiator_user_id text NOT NULL REFERENCES "user" ON DELETE CASCADE,
	expected_key_version integer NOT NULL,
	created_at timestamptz NOT NULL DEFAULT now(),
	idle_expires_at timestamptz NOT NULL,
	absolute_expires_at timestamptz NOT NULL,
	completed_at timestamptz,
	CONSTRAINT vault_key_rotation_plan_deadlines_check CHECK (idle_expires_at <= absolute_expires_at)
);
CREATE INDEX vault_key_rotation_plan_vault_idx ON vault_key_rotation_plan (vault_id);

-- Each record holds what the client reads and, once uploaded, what finalization writes.
CREATE TABLE vault_key_rotation_plan_record (
	plan_id text NOT NULL REFERENCES vault_key_rotation_plan ON DELETE CASCADE,
	kind vault_key_rotation_manifest_kind NOT NULL,
	entity_id text NOT NULL,
	expected_version integer NOT NULL,
	input text NOT NULL,
	output text,
	PRIMARY KEY (plan_id, kind, entity_id)
);

-- ---------------------------------------------------------------------------
-- Invitations
-- ---------------------------------------------------------------------------

CREATE TYPE invitation_status AS ENUM ('pending', 'accepted', 'declined', 'expired');

CREATE TABLE team_invitation (
	id text PRIMARY KEY,
	team_id text NOT NULL REFERENCES team ON DELETE CASCADE,
	email text NOT NULL,
	role team_role NOT NULL DEFAULT 'member',
	invited_by_id text NOT NULL REFERENCES "user" ON DELETE CASCADE,
	status invitation_status NOT NULL DEFAULT 'pending',
	token_hash text NOT NULL UNIQUE,
	expires_at timestamptz NOT NULL,
	accepted_at timestamptz,
	created_at timestamptz NOT NULL DEFAULT now()
);
CREATE INDEX team_invitation_team_id_idx ON team_invitation (team_id);
CREATE INDEX team_invitation_email_idx ON team_invitation (email);

-- Vaults that somebody shall get once they have accepted their Invitation. It is a wish without keys, and it
-- counts only as long as whoever made it manages the Vault.
CREATE TABLE team_invitation_vault (
	invitation_id text NOT NULL REFERENCES team_invitation ON DELETE CASCADE,
	vault_id text NOT NULL REFERENCES vault ON DELETE CASCADE,
	role vault_role NOT NULL CHECK (role <> 'owner'),
	requested_by_id text NOT NULL REFERENCES "user" ON DELETE CASCADE,
	PRIMARY KEY (invitation_id, vault_id)
);
CREATE INDEX team_invitation_vault_vault_id_idx ON team_invitation_vault (vault_id);

-- ---------------------------------------------------------------------------
-- Share links, and codes from an email
-- ---------------------------------------------------------------------------

CREATE TYPE share_link_status AS ENUM ('active', 'expired', 'exhausted', 'revoked');
CREATE TYPE share_link_access_mode AS ENUM ('anyone', 'email-restricted');

-- The key of a share link is only in the link.
CREATE TABLE share_link (
	id text PRIMARY KEY,
	item_id text NOT NULL REFERENCES item ON DELETE CASCADE,
	created_by_id text NOT NULL REFERENCES "user" ON DELETE CASCADE,
	token_hash text UNIQUE,
	status share_link_status NOT NULL DEFAULT 'active',
	-- For everybody who has the link, or for one address.
	access_mode share_link_access_mode NOT NULL DEFAULT 'anyone',
	allowed_email text,
	-- Whether the page behind the link shows the name of whoever made it.
	shows_sender boolean NOT NULL DEFAULT false,
	encrypted_item_data text,
	encryption_iv text,
	is_one_time_use boolean NOT NULL DEFAULT false,
	access_count integer NOT NULL DEFAULT 0,
	max_access_count integer,
	last_accessed_at timestamptz,
	expires_at timestamptz NOT NULL,
	ended_at timestamptz,
	created_at timestamptz NOT NULL DEFAULT now(),
	CONSTRAINT share_link_allowed_email_with_mode
		CHECK ((access_mode = 'email-restricted') = (allowed_email IS NOT NULL)),
	-- The content of a link lasts as long as the link. The token goes 30 days later, and the row stays for
	-- the access log.
	CONSTRAINT share_link_content_ends_with_link CHECK (
		CASE WHEN status = 'active'
			THEN ended_at IS NULL AND token_hash IS NOT NULL AND num_nulls(encrypted_item_data, encryption_iv) = 0
			ELSE ended_at IS NOT NULL AND num_nonnulls(encrypted_item_data, encryption_iv) = 0
		END
	)
);
CREATE INDEX share_link_item_id_idx ON share_link (item_id);
CREATE INDEX share_link_created_by_id_idx ON share_link (created_by_id);
CREATE INDEX share_link_status_idx ON share_link (status);

CREATE TABLE share_access_log (
	id text PRIMARY KEY,
	share_link_id text NOT NULL REFERENCES share_link ON DELETE CASCADE,
	accessed_by_email text,
	success boolean NOT NULL,
	failure_reason text,
	-- Refusals for the same reason are one row. The number says how many they were.
	tries integer NOT NULL DEFAULT 1,
	accessed_at timestamptz NOT NULL DEFAULT now()
);
CREATE INDEX share_access_log_share_link_id_idx ON share_access_log (share_link_id);
CREATE INDEX share_access_log_accessed_at_idx ON share_access_log (accessed_at);

-- Every code that proves an address. It belongs to its purpose, to the share link or the User it was made
-- for, and to one address.
CREATE TABLE verification_code (
	id text PRIMARY KEY,
	purpose text NOT NULL CHECK (purpose IN ('recovery', 'share_email', 'email_change')),
	share_link_id text REFERENCES share_link ON DELETE CASCADE,
	user_id text REFERENCES "user" ON DELETE CASCADE,
	email text NOT NULL,
	code_hash text NOT NULL,
	attempts integer NOT NULL DEFAULT 0,
	max_attempts integer NOT NULL DEFAULT 5,
	expires_at timestamptz NOT NULL,
	used_at timestamptz,
	created_at timestamptz NOT NULL DEFAULT now(),
	CHECK ((share_link_id IS NOT NULL) = (purpose = 'share_email')),
	CHECK ((user_id IS NOT NULL) = (purpose = 'email_change'))
);
CREATE INDEX verification_code_email_idx ON verification_code (email);
CREATE INDEX verification_code_share_link_id_idx ON verification_code (share_link_id);
CREATE INDEX verification_code_user_id_idx ON verification_code (user_id);

-- What the administrators decide for the whole Server. One row, or none as long as nobody changed it.
CREATE TABLE server_setting (
	only_row boolean PRIMARY KEY DEFAULT true CHECK (only_row),
	share_links_open boolean NOT NULL
);

-- ---------------------------------------------------------------------------
-- Changes: what a client asked for, and what everybody else hears of it
-- ---------------------------------------------------------------------------

CREATE TYPE operation_kind AS ENUM (
	'create_item', 'update_item', 'set_item_favorite', 'trash_item', 'restore_item', 'move_item',
	'permanently_delete_item', 'create_share', 'create_vault', 'import_items', 'update_vault', 'delete_vault'
);
CREATE TYPE operation_outcome_status AS ENUM ('applied', 'rejected');
CREATE TYPE operation_rejection_code AS ENUM (
	'invalid_ciphertext', 'vault_access_denied', 'vault_read_only', 'item_id_conflict', 'item_not_found',
	'item_version_conflict', 'item_trashed', 'item_not_trashed', 'source_vault_mismatch',
	'target_vault_access_denied', 'target_vault_read_only', 'attachment_state_conflict', 'vault_id_conflict',
	'team_membership_required', 'vault_key_superseded', 'vault_has_changed'
);

-- The one answer to an Operation. A client that missed it asks again under the same ID, so it outlives the
-- Item and the Vault. The shape holds every writer to what each kind may answer.
CREATE TABLE operation_outcome (
	user_id text NOT NULL REFERENCES "user" ON DELETE CASCADE,
	operation_id text NOT NULL CONSTRAINT operation_outcome_id_length CHECK (length(operation_id) BETWEEN 1 AND 255),
	operation_kind operation_kind NOT NULL,
	request_fingerprint bytea NOT NULL
		CONSTRAINT operation_outcome_fingerprint_length CHECK (octet_length(request_fingerprint) = 32),
	result_status operation_outcome_status NOT NULL,
	entity_id text,
	entity_version integer,
	applied_payload jsonb CONSTRAINT operation_outcome_applied_payload_size
		CHECK (applied_payload IS NULL OR octet_length(applied_payload::text) <= 4096),
	rejection_code operation_rejection_code,
	resolved_at timestamptz NOT NULL DEFAULT now(),
	PRIMARY KEY (user_id, operation_id),
	CONSTRAINT operation_outcome_result_shape CHECK ((
		(result_status = 'applied' AND rejection_code IS NULL AND (
			(operation_kind IN ('create_item', 'update_item', 'set_item_favorite', 'trash_item', 'restore_item', 'move_item', 'permanently_delete_item')
				AND entity_id IS NOT NULL AND entity_version IS NOT NULL AND applied_payload IS NULL)
			OR (operation_kind = 'create_share'
				AND entity_id IS NULL AND entity_version IS NULL AND applied_payload IS NOT NULL
				AND jsonb_typeof(applied_payload) = 'object'
				AND applied_payload ?& ARRAY['shareLinkId', 'baseShareUrl', 'expiresAt']
				AND jsonb_typeof(applied_payload->'shareLinkId') = 'string'
				AND jsonb_typeof(applied_payload->'baseShareUrl') = 'string'
				AND jsonb_typeof(applied_payload->'expiresAt') = 'string'
				AND applied_payload - ARRAY['shareLinkId', 'baseShareUrl', 'expiresAt'] = '{}'::jsonb)
			OR (operation_kind IN ('create_vault', 'update_vault', 'delete_vault')
				AND entity_id IS NULL AND entity_version IS NULL AND applied_payload IS NOT NULL
				AND jsonb_typeof(applied_payload) = 'object'
				AND applied_payload ?& ARRAY['vaultId']
				AND jsonb_typeof(applied_payload->'vaultId') = 'string'
				AND applied_payload - ARRAY['vaultId'] = '{}'::jsonb)
			OR (operation_kind = 'import_items'
				AND entity_id IS NULL AND entity_version IS NULL AND applied_payload IS NOT NULL
				AND jsonb_typeof(applied_payload) = 'object'
				AND applied_payload ?& ARRAY['vaultId', 'importedCount']
				AND jsonb_typeof(applied_payload->'vaultId') = 'string'
				AND jsonb_typeof(applied_payload->'importedCount') = 'number'
				AND (applied_payload->>'importedCount')::numeric = trunc((applied_payload->>'importedCount')::numeric)
				AND (applied_payload->>'importedCount')::numeric BETWEEN 0 AND 200
				AND applied_payload - ARRAY['vaultId', 'importedCount'] = '{}'::jsonb)
		))
		OR (result_status = 'rejected' AND rejection_code IS NOT NULL
			AND entity_id IS NULL AND entity_version IS NULL AND applied_payload IS NULL AND (
			(operation_kind IN ('create_item', 'update_item', 'set_item_favorite', 'trash_item', 'restore_item', 'move_item', 'permanently_delete_item')
				AND rejection_code IN (
					'invalid_ciphertext', 'vault_access_denied', 'vault_read_only', 'item_id_conflict', 'item_not_found',
					'item_version_conflict', 'item_trashed', 'item_not_trashed', 'source_vault_mismatch',
					'target_vault_access_denied', 'target_vault_read_only', 'attachment_state_conflict', 'vault_key_superseded'
				))
			OR (operation_kind = 'create_share' AND rejection_code IN ('item_not_found', 'vault_read_only'))
			OR (operation_kind = 'create_vault' AND rejection_code IN ('vault_id_conflict', 'team_membership_required'))
			OR (operation_kind = 'update_vault' AND rejection_code = 'vault_access_denied')
			OR (operation_kind = 'delete_vault' AND rejection_code IN ('vault_access_denied', 'vault_has_changed'))
			OR (operation_kind = 'import_items' AND rejection_code IN (
				'invalid_ciphertext', 'vault_access_denied', 'vault_read_only', 'item_id_conflict', 'vault_key_superseded'
			))
		))
	) IS TRUE)
);

CREATE TYPE sync_event_type AS ENUM (
	'item_created', 'item_updated', 'item_deleted', 'item_restored', 'item_permanently_deleted', 'item_moved',
	'vault_created', 'vault_updated', 'vault_deleted', 'vault_access_revoked', 'vault_member_added',
	'vault_member_removed', 'vault_key_rotated', 'travel_mode_updated', 'operation_resolved',
	'item_favorite_updated', 'items_imported'
);
CREATE TYPE sync_entity_type AS ENUM ('item', 'vault', 'vault_member', 'vault_key', 'user', 'operation');

-- What devices ask for again and again. An event goes to everybody in its Vault, or to its User alone if it
-- has none. `seq` follows the order in which the changes became visible, see `db/events.rs`.
CREATE TABLE sync_event (
	id text PRIMARY KEY,
	seq bigserial NOT NULL,
	event_type sync_event_type NOT NULL,
	entity_type sync_entity_type NOT NULL,
	entity_id text NOT NULL,
	vault_id text REFERENCES vault ON DELETE SET NULL,
	-- Others still read it after the User has deleted the Account.
	user_id text NOT NULL,
	created_at timestamptz NOT NULL DEFAULT now()
);
CREATE INDEX sync_event_seq_idx ON sync_event (seq);
CREATE INDEX sync_event_vault_id_idx ON sync_event (vault_id);
CREATE INDEX sync_event_user_id_idx ON sync_event (user_id);

-- Every place in the event log belongs to one history. A database that is restored from a backup starts a
-- new one, because devices may have seen events that are not in the backup.
CREATE TABLE sync_history (
	only_row boolean PRIMARY KEY DEFAULT true CHECK (only_row),
	id text NOT NULL DEFAULT gen_random_uuid()::text,
	-- Up to here the events are gone. Whoever stopped before that has to load everything again.
	pruned_through bigint NOT NULL DEFAULT 0
);
INSERT INTO sync_history DEFAULT VALUES;

-- The log that the administrators of a Team read. It outlives the User.
CREATE TABLE audit_log (
	id text PRIMARY KEY,
	user_id text NOT NULL,
	action text NOT NULL,
	entity_type text,
	entity_id text,
	metadata text,
	ip_address text,
	user_agent text,
	created_at timestamptz NOT NULL DEFAULT now()
);
CREATE INDEX audit_log_user_id_idx ON audit_log (user_id);
CREATE INDEX audit_log_action_idx ON audit_log (action);
CREATE INDEX audit_log_created_at_idx ON audit_log (created_at);

-- ---------------------------------------------------------------------------
-- Files and pictures
-- ---------------------------------------------------------------------------

-- Stored files to delete. An entry outlives the Account, Team, Vault or Item, so no foreign key may remove
-- it. A picture is listed before its upload and taken off by the change that uses it.
CREATE TABLE stored_object_cleanup (
	object_key text PRIMARY KEY,
	due_at timestamptz NOT NULL DEFAULT now(),
	last_attempted_at timestamptz
);
CREATE INDEX stored_object_cleanup_order_idx ON stored_object_cleanup (last_attempted_at NULLS FIRST, due_at);

-- Triggers see every way a row disappears, also the cascades from a Vault or an Account.
-- Arguments: the column with the key and, optionally, the column that says when the file is due.
CREATE FUNCTION queue_stored_object_cleanup() RETURNS trigger
	LANGUAGE plpgsql
	AS $$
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
-- An upload that was never registered. Its URL may still be used until the reservation expires.
CREATE TRIGGER queue_stored_object_cleanup AFTER DELETE ON pending_attachment_upload
	FOR EACH ROW WHEN (OLD.consumed_at IS NULL)
	EXECUTE FUNCTION queue_stored_object_cleanup('storage_key', 'expires_at');
CREATE TRIGGER queue_stored_object_cleanup AFTER DELETE ON team
	FOR EACH ROW EXECUTE FUNCTION queue_stored_object_cleanup('image_key');
CREATE TRIGGER queue_stored_object_cleanup AFTER DELETE ON vault
	FOR EACH ROW EXECUTE FUNCTION queue_stored_object_cleanup('image_key');
CREATE TRIGGER queue_replaced_image_cleanup AFTER UPDATE OF image_key ON team
	FOR EACH ROW WHEN (OLD.image_key IS DISTINCT FROM NEW.image_key)
	EXECUTE FUNCTION queue_stored_object_cleanup('image_key');
CREATE TRIGGER queue_replaced_image_cleanup AFTER UPDATE OF image_key ON vault
	FOR EACH ROW WHEN (OLD.image_key IS DISTINCT FROM NEW.image_key)
	EXECUTE FUNCTION queue_stored_object_cleanup('image_key');

-- The icons of websites, and which websites have none. The one that nobody has asked for the longest makes
-- room for a new one.
CREATE TYPE favicon_status AS ENUM ('pending', 'fetched', 'failed');
CREATE TABLE favicon (
	domain text PRIMARY KEY,
	status favicon_status NOT NULL DEFAULT 'pending',
	image_data bytea,
	content_type text,
	fetched_at timestamptz,
	failed_at timestamptz,
	fail_count integer NOT NULL DEFAULT 0,
	used_at timestamptz NOT NULL DEFAULT now(),
	created_at timestamptz NOT NULL DEFAULT now(),
	updated_at timestamptz NOT NULL DEFAULT now()
);
CREATE INDEX favicon_status_idx ON favicon (status);
CREATE INDEX favicon_fetched_at_idx ON favicon (fetched_at);
CREATE INDEX favicon_failed_at_idx ON favicon (failed_at);
CREATE INDEX favicon_used_at_idx ON favicon (used_at);
