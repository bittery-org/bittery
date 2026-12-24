-- An Invitation that was answered keeps neither wrapped keys nor wishes.
UPDATE team_invitation SET pending_vault_keys = NULL WHERE status IN ('accepted', 'declined');
DELETE FROM team_invitation_vault WHERE invitation_id IN
    (SELECT id FROM team_invitation WHERE status IN ('accepted', 'declined'));
