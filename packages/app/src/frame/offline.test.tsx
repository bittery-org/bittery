import { afterEach, expect, mock, test } from "bun:test";
import { m } from "@bittery/i18n/paraglide/messages";
import { cleanup, render, screen } from "@testing-library/react";
import { sayStateOf } from "./state-of";

let offline: { completeAt: string | null } | null = null;
let items: unknown[] = [];
mock.module("@bittery/client-runtime/react", () => ({
	useRuntimeSession: () => ({ offline }),
}));
mock.module("../items/items-provider", () => ({
	useItems: () => ({ items, trashedItems: [] }),
}));
const { OfflineLine, useHasNothingYet } = await import("./offline");
afterEach(cleanup);

const said = ({ day, time }: { day?: string; time: string }) =>
	[day, time].filter(Boolean).join(" / ");

test("how old something is has its day only if that was not today", () => {
	const now = new Date(2026, 11, 24, 15, 0);
	const at = (day: number) =>
		sayStateOf(new Date(2026, 11, day, 10, 12).toISOString(), said, said, now);
	expect(at(24)).not.toContain("/");
	expect(at(24)).toContain("10:12");
	expect(at(23)).toContain("23");
	expect(at(23)).toContain("/");
});

test("with a connection there is no line, and without one it never claims to be complete", () => {
	const { rerender } = render(<OfflineLine />);
	expect(screen.queryByRole("status")).toBeNull();

	offline = { completeAt: null };
	rerender(<OfflineLine />);
	expect(screen.getByRole("status").textContent).toContain(
		m.offline_incomplete(),
	);
});

test("only a Device that never had anything has nothing yet", () => {
	const Asks = () => <p>{String(useHasNothingYet())}</p>;
	const answer = (
		state: typeof offline,
		there: unknown[],
	): string | null | undefined => {
		offline = state;
		items = there;
		cleanup();
		return render(<Asks />).container.textContent;
	};
	expect(answer({ completeAt: null }, [])).toBe("true");
	expect(answer({ completeAt: null }, [{}])).toBe("false");
	// An empty Account is complete, and says that it is empty.
	expect(answer({ completeAt: "2026-12-24T10:12:00Z" }, [])).toBe("false");
	expect(answer(null, [])).toBe("false");
});
