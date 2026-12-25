-- Refusals for the same reason are one row. The number says how many they were.
ALTER TABLE share_access_log ADD COLUMN tries INTEGER NOT NULL DEFAULT 1;
