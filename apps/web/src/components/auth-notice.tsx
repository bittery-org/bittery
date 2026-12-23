import type { ReactNode } from "react";

/** What a person has to know before they go on, where a toast would be gone too soon. */
export function AuthNotice({ children }: { children: ReactNode }) {
	return (
		<div
			role="alert"
			data-testid="auth-notice"
			className="rounded-xl border border-amber-200/60 bg-amber-50/40 px-4 py-3.5 text-amber-900 text-sm leading-relaxed dark:border-amber-800/40 dark:bg-amber-950/20 dark:text-amber-100"
		>
			{children}
		</div>
	);
}
