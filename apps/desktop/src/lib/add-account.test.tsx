import { afterEach, expect, mock, test } from "bun:test";
import type { Platform } from "@bittery/app";
import { cleanup, fireEvent, render, screen } from "@testing-library/react";

const navigate = mock((_to: object) => {});
const router = await import("@tanstack/react-router");
mock.module("@tanstack/react-router", () => ({
	...router,
	useNavigate: () => navigate,
}));
mock.module("@bittery/client-runtime/react", () => ({
	useRuntimeAccountIdentity: () => null,
}));
mock.module("@bittery/app", () => ({
	knockAt() {},
	requireUnlocked() {},
	OpenApp: ({ platform }: { platform: Platform }) => (
		<button type="button" onClick={platform.onAddAccount}>
			Add an account
		</button>
	),
}));
mock.module("@/lib/native", () => ({ restart() {}, saveFile() {} }));
mock.module("@/lib/ask-server", () => ({ askServer: () => fetch }));
const { Route } = await import("../routes/_app");

afterEach(cleanup);

test("the menu has asked before somebody adds an Account, so nothing else asks", () => {
	const App = Route.options.component as () => React.ReactNode;
	render(<App />);
	fireEvent.click(screen.getByText("Add an account"));
	expect(navigate.mock.calls).toEqual([
		[{ to: "/login", search: { isAdding: true }, ignoreBlocker: true }],
	]);
});
