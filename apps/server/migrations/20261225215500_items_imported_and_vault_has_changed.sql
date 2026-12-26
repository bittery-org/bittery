-- An Import is one event about its Vault, and it says that Items came in.
ALTER TYPE public.sync_event_type ADD VALUE 'items_imported';
-- A Vault with more in it than the person confirmed is not deleted.
ALTER TYPE public.operation_rejection_code ADD VALUE 'vault_has_changed';
