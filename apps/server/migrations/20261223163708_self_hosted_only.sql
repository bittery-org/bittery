-- Bittery is only self-hosted (ADR 0016). Plans, payments, the hosted waitlist and the code that
-- confirmed an email at signup are gone.
DROP TABLE stripe_event_log;
DROP TABLE beta_waitlist;
DROP TABLE signup_verification;

ALTER TABLE team
    DROP COLUMN member_limit,
    DROP COLUMN billing_plan,
    DROP COLUMN billing_status,
    DROP COLUMN stripe_customer_id,
    DROP COLUMN stripe_subscription_id,
    DROP COLUMN stripe_subscription_item_id,
    DROP COLUMN stripe_price_id,
    DROP COLUMN seats_purchased,
    DROP COLUMN current_period_end,
    DROP COLUMN cancel_at_period_end;
DROP TYPE public.billing_plan;
DROP TYPE public.billing_status;

-- Only a plan created the type `family`.
ALTER TYPE public.team_type RENAME TO team_type_with_family;
CREATE TYPE public.team_type AS ENUM ('personal', 'organization');
ALTER TABLE team
    ALTER COLUMN type DROP DEFAULT,
    ALTER COLUMN type TYPE public.team_type
        USING replace(type::text, 'family', 'organization')::public.team_type,
    ALTER COLUMN type SET DEFAULT 'personal';
DROP TYPE public.team_type_with_family;

-- Both only counted against the storage of a plan.
ALTER TABLE pending_attachment_upload DROP COLUMN team_id;
ALTER TABLE item_attachment DROP COLUMN storage_size;

-- Nothing is refused because of a plan any more. Every other shape stays the same.
DELETE FROM operation_outcome WHERE rejection_code IN (
    'share_entitlement_denied',
    'share_limit_reached',
    'vault_sharing_entitlement_denied',
    'shared_vault_limit_reached'
);
ALTER TABLE operation_outcome DROP CONSTRAINT operation_outcome_result_shape;
ALTER TYPE public.operation_rejection_code RENAME TO operation_rejection_code_with_plans;
CREATE TYPE public.operation_rejection_code AS ENUM (
    'invalid_ciphertext',
    'vault_access_denied',
    'vault_read_only',
    'item_id_conflict',
    'item_not_found',
    'item_version_conflict',
    'item_trashed',
    'item_not_trashed',
    'source_vault_mismatch',
    'target_vault_access_denied',
    'target_vault_read_only',
    'attachment_state_conflict',
    'vault_id_conflict',
    'team_membership_required',
    'vault_key_superseded'
);
ALTER TABLE operation_outcome
    ALTER COLUMN rejection_code TYPE public.operation_rejection_code
    USING rejection_code::text::public.operation_rejection_code;
DROP TYPE public.operation_rejection_code_with_plans;
ALTER TABLE operation_outcome
    ADD CONSTRAINT operation_outcome_result_shape CHECK ((
        (result_status = 'applied'
            AND rejection_code IS NULL
            AND rejection_details IS NULL
            AND (
                (operation_kind IN (
                        'create_item',
                        'update_item',
                        'set_item_favorite',
                        'trash_item',
                        'restore_item',
                        'move_item',
                        'permanently_delete_item'
                    )
                    AND entity_id IS NOT NULL
                    AND entity_version IS NOT NULL
                    AND applied_payload IS NULL)
                OR
                (operation_kind = 'create_share'
                    AND entity_id IS NULL
                    AND entity_version IS NULL
                    AND applied_payload IS NOT NULL
                    AND jsonb_typeof(applied_payload) = 'object'
                    AND applied_payload ?& ARRAY['shareLinkId', 'baseShareUrl', 'expiresAt']
                    AND jsonb_typeof(applied_payload->'shareLinkId') = 'string'
                    AND jsonb_typeof(applied_payload->'baseShareUrl') = 'string'
                    AND jsonb_typeof(applied_payload->'expiresAt') = 'string'
                    AND applied_payload - ARRAY['shareLinkId', 'baseShareUrl', 'expiresAt'] = '{}'::jsonb)
                OR
                (operation_kind IN ('create_vault', 'update_vault', 'delete_vault')
                    AND entity_id IS NULL
                    AND entity_version IS NULL
                    AND applied_payload IS NOT NULL
                    AND jsonb_typeof(applied_payload) = 'object'
                    AND applied_payload ?& ARRAY['vaultId']
                    AND jsonb_typeof(applied_payload->'vaultId') = 'string'
                    AND applied_payload - ARRAY['vaultId'] = '{}'::jsonb)
                OR
                (operation_kind = 'import_items'
                    AND entity_id IS NULL
                    AND entity_version IS NULL
                    AND applied_payload IS NOT NULL
                    AND jsonb_typeof(applied_payload) = 'object'
                    AND applied_payload ?& ARRAY['vaultId', 'importedCount']
                    AND jsonb_typeof(applied_payload->'vaultId') = 'string'
                    AND jsonb_typeof(applied_payload->'importedCount') = 'number'
                    AND (applied_payload->>'importedCount')::numeric = trunc((applied_payload->>'importedCount')::numeric)
                    AND (applied_payload->>'importedCount')::numeric BETWEEN 0 AND 200
                    AND applied_payload - ARRAY['vaultId', 'importedCount'] = '{}'::jsonb))
            )
        OR
        (result_status = 'rejected'
            AND entity_id IS NULL
            AND entity_version IS NULL
            AND applied_payload IS NULL
            AND rejection_code IS NOT NULL
            AND (
                (operation_kind = 'create_share'
                    AND rejection_details IS NULL
                    AND rejection_code IN (
                        'item_not_found',
                        'vault_read_only'
                    ))
                OR
                (operation_kind IN (
                        'create_item',
                        'update_item',
                        'set_item_favorite',
                        'trash_item',
                        'restore_item',
                        'move_item',
                        'permanently_delete_item'
                    )
                    AND rejection_code IN ('invalid_ciphertext', 'vault_access_denied', 'vault_read_only', 'item_id_conflict', 'item_not_found', 'item_version_conflict', 'item_trashed', 'item_not_trashed', 'source_vault_mismatch', 'target_vault_access_denied', 'target_vault_read_only', 'attachment_state_conflict', 'vault_key_superseded'))
                OR
                (operation_kind = 'create_vault'
                    AND rejection_details IS NULL
                    AND rejection_code IN (
                        'vault_id_conflict',
                        'team_membership_required'
                    ))
                OR
                (operation_kind IN ('update_vault', 'delete_vault')
                    AND rejection_details IS NULL
                    AND rejection_code = 'vault_access_denied')
                OR
                (operation_kind = 'import_items'
                    AND rejection_details IS NULL
                    AND rejection_code IN (
                        'invalid_ciphertext',
                        'vault_access_denied',
                        'vault_read_only',
                        'item_id_conflict',
                        'vault_key_superseded'
                    )))
            )
    ) IS TRUE);
