-- Every place in the event log belongs to one history. A database that is restored from a backup starts
-- a new one, because Devices may have seen events that are not in the backup.
CREATE TABLE "sync_history" (
	"only_row" boolean PRIMARY KEY DEFAULT true CHECK ("only_row"),
	"id" text NOT NULL DEFAULT gen_random_uuid()::text,
	-- Up to here the events are gone. Whoever stopped before that has to load everything again.
	"pruned_through" bigint NOT NULL DEFAULT 0
);
INSERT INTO "sync_history" DEFAULT VALUES;
