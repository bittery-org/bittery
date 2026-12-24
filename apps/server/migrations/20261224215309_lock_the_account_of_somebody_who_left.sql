-- Which Team invited the User who made this Account. Only that Team may lock it, and nobody can lock an
-- Account that was there before.
ALTER TABLE "user" ADD COLUMN "made_by_team_id" text REFERENCES "team" ("id") ON DELETE SET NULL;

-- Whoever is in here gets no Session. It ends with its Team, because nobody else could undo it.
CREATE TABLE "account_lock" (
	"user_id" text PRIMARY KEY REFERENCES "user" ("id") ON DELETE CASCADE,
	"team_id" text NOT NULL REFERENCES "team" ("id") ON DELETE CASCADE,
	"locked_by_name" text NOT NULL,
	"locked_at" timestamp with time zone DEFAULT now() NOT NULL
);
CREATE INDEX "account_lock_team_id_idx" ON "account_lock" ("team_id");
