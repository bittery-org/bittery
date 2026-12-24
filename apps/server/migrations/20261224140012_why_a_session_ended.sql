-- Why somebody else ended a Session, for as long as it would have lasted. The device that comes back with
-- its token hears it and gives up what it has.
CREATE TABLE "ended_session" (
	"token_id" text PRIMARY KEY NOT NULL,
	"reason" text NOT NULL,
	"expires_at" timestamptz NOT NULL,
	CONSTRAINT "ended_session_reason_check" CHECK ("reason" IN ('signed_out', 'removed_from_team'))
);
CREATE INDEX "ended_session_expires_at_idx" ON "ended_session" ("expires_at");
