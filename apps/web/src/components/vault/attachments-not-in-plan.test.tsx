import { afterEach, expect, mock, test } from "bun:test";
import { cleanup, render } from "@testing-library/react";
import type { ReactNode } from "react";

let billingEnabled = true;
let role: string | null = "owner";
mock.module("@bittery/client-runtime/react", () => ({
	useRuntimeEntitlements: () => ({ status: "ready", data: { billingEnabled } }),
	useRuntimeCurrentUser: () =>
		role === null ? { status: "offline" } : { status: "ready", data: { role } },
}));
mock.module("@tanstack/react-router", () => ({
	Link: ({ to, children }: { to: string; children: ReactNode }) => (
		<a href={to}>{children}</a>
	),
}));
mock.module("@/providers/i18n-provider", () => ({
	useI18n: () => ({
		m: new Proxy({}, { get: (_target, key) => () => String(key) }),
	}),
}));
const { AttachmentsNotInPlan } = await import("./attachments-not-in-plan");

afterEach(cleanup);

const NOT_IN_PLAN = "vaults_detail_items_attachments_not_in_plan";

for (const [who, currentRole, billing, text, link] of [
	[
		"an owner gets the way to the plans",
		"owner",
		true,
		NOT_IN_PLAN,
		"/billing",
	],
	[
		"an admin gets the way to the plans",
		"admin",
		true,
		NOT_IN_PLAN,
		"/billing",
	],
	["a member reads whom to ask", "member", true, `${NOT_IN_PLAN}_ask`, null],
	[
		"nobody is sent to plans that do not exist",
		"owner",
		false,
		NOT_IN_PLAN,
		null,
	],
	["an unknown role is not guessed", null, true, NOT_IN_PLAN, null],
] as const)
	test(who, () => {
		role = currentRole;
		billingEnabled = billing;
		const view = render(<AttachmentsNotInPlan />);
		expect(view.getByText(text)).toBeTruthy();
		expect(view.queryByRole("link")?.getAttribute("href") ?? null).toBe(link);
	});
