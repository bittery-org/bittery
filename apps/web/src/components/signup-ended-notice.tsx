import type { SignupForm } from "@/hooks/use-signup-form";
import { useI18n } from "@/providers/i18n-provider";
import { AuthNotice } from "./auth-notice";

/** What became of the Account and of the saved Emergency Kit after a signup that did not finish. */
export function SignupEndedNotice({ ended }: Pick<SignupForm, "ended">) {
	const { m } = useI18n();
	if (ended === null) return null;
	return (
		<AuthNotice>
			{ended === "outcomeUnknown"
				? m.auth_signup_notice_outcome_unknown()
				: m.auth_signup_notice_not_created()}
		</AuthNotice>
	);
}
