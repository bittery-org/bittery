-- Which tab of the browser holds this Session. `client_id` stays the browser, so every tab has a Session
-- of its own and the device list still shows one entry.
ALTER TABLE "session" ADD COLUMN "client_tab" text;
