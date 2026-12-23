-- Losing access marks a Vault as due for a new key. Replacing the key clears the mark.
ALTER TABLE vault ADD COLUMN key_rotation_due boolean DEFAULT false NOT NULL;

-- A plan replaces the key of one Vault and knows no other intent. Plans live for a day at most, so
-- none is carried over. A plan that can no longer be used is deleted; `completed_at` is its state.
DROP TABLE vault_key_rotation_plan_staged_output;
DELETE FROM vault_key_rotation_plan;
ALTER TABLE vault_key_rotation_plan
    DROP COLUMN reason,
    DROP COLUMN authorization_context,
    DROP COLUMN excluded_user_id,
    DROP COLUMN state,
    DROP COLUMN stale_reason,
    DROP COLUMN failure_message;
DROP TYPE vault_key_rotation_plan_state;
DROP TYPE vault_key_rotation_stale_reason;

-- Each record holds what the client reads and, once uploaded, what finalization writes.
ALTER TABLE vault_key_rotation_plan_manifest RENAME TO vault_key_rotation_plan_record;
ALTER TABLE vault_key_rotation_plan_record RENAME COLUMN payload TO input;
ALTER TABLE vault_key_rotation_plan_record ADD COLUMN output text;

-- Nothing ever read the history. The audit log records who replaced a key.
DROP TABLE vault_key_rotation;
DROP TYPE key_rotation_reason;
