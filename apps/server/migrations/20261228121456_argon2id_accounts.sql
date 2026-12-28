-- Every Account has the one profile of `packages/crypto/kdf-policy.json`, so no row names it. The Server does not
-- come here with a database whose Accounts were made with an earlier one, see `run_migrations`.
ALTER TABLE "user"
	DROP COLUMN kdf_algorithm,
	DROP COLUMN kdf_iterations,
	DROP COLUMN kdf_schema_version;

-- Which Server the client has named. Its proof is for that one alone.
DELETE FROM login_attempt;
ALTER TABLE login_attempt ADD COLUMN server_name text NOT NULL;
