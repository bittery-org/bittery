-- Item and Import Operations retain `vault_key_superseded`. Every other shape stays the same. The
-- value itself comes from the migration before, because one transaction cannot add and use it.
ALTER TABLE operation_outcome DROP CONSTRAINT operation_outcome_result_shape;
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
                        'vault_read_only',
                        'share_entitlement_denied',
                        'share_limit_reached'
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
                        'team_membership_required',
                        'vault_sharing_entitlement_denied',
                        'shared_vault_limit_reached'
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
