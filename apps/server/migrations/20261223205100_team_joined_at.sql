-- Somebody can join a Team with an Account that exists already. The Team sees what they do from then on.
ALTER TABLE "user" ADD COLUMN team_joined_at timestamptz NOT NULL DEFAULT now();
