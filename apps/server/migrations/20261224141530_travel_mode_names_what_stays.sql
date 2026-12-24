-- Travel mode names the Vaults that stay. So a Vault that somebody shares during the journey does not
-- appear, and any number can go. A row is there as long as it is on.
DELETE FROM "user_travel_mode";
ALTER TABLE "user_travel_mode"
	DROP COLUMN "enabled",
	DROP COLUMN "hidden_vault_ids",
	DROP COLUMN "enabled_at",
	DROP COLUMN "updated_at",
	ADD COLUMN "staying_vault_ids" text[] NOT NULL;

-- Whether the User may be sent anything about this Vault. Without Travel mode everything stays.
CREATE FUNCTION "stays_with"("person" text, "vault" text) RETURNS boolean
	LANGUAGE sql STABLE PARALLEL SAFE
	AS $$
		SELECT NOT EXISTS (
			SELECT 1 FROM "user_travel_mode" "travel"
			WHERE "travel"."user_id" = "person" AND NOT "vault" = ANY("travel"."staying_vault_ids")
		)
	$$;
