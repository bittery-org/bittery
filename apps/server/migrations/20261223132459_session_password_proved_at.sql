-- When the User last proved the master password for this Session. Renewing a Session keeps the value.
-- NULL means never, so a Session from before this column needs a new sign-in for a credential change.
ALTER TABLE "session" ADD COLUMN "password_proved_at" timestamptz;
