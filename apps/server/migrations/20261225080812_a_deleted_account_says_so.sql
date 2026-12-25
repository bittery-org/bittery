ALTER TABLE "ended_session" DROP CONSTRAINT "ended_session_reason_check";
ALTER TABLE "ended_session" ADD CONSTRAINT "ended_session_reason_check" CHECK ("reason" IN ('signed_out', 'removed_from_team', 'account_deleted'));
