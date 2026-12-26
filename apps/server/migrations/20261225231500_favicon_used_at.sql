-- The icon that nobody has asked for the longest makes room for a new one.
ALTER TABLE favicon ADD COLUMN used_at timestamptz NOT NULL DEFAULT now();
CREATE INDEX favicon_used_at_idx ON favicon (used_at);
