-- A renewal replaces the token. The replaced one stays valid for a moment, because the reply with the
-- new one can get lost and other requests are still on their way with the old one.
ALTER TABLE "session" ADD COLUMN "replaced_id" text;
ALTER TABLE "session" ADD COLUMN "replaced_id_expires_at" timestamptz;
CREATE INDEX "session_replaced_id_idx" ON "session" ("replaced_id") WHERE "replaced_id" IS NOT NULL;
