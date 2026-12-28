-- On its own, because a transaction cannot use a value that it has added.
ALTER TYPE operation_rejection_code ADD VALUE 'limit_reached';
