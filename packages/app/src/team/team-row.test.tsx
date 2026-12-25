import { afterEach, expect, mock, test } from "bun:test";
import { I18nProvider } from "@bittery/i18n/react/browser";
import {
	act,
	cleanup,
	fireEvent,
	render,
	screen,
} from "@testing-library/react";

const rename = mock(async (_input: object) => {});
const command = (mutateAsync: unknown) => () => ({
	mutateAsync,
	isPending: false,
});
const react = await import("@bittery/client-runtime/react");
mock.module("@bittery/client-runtime/react", () => ({
	...react,
	useRuntimeUpdateTeam: command(rename),
	useRuntimeSetTeamImage: command(async () => {}),
}));
const { toast } = await import("@bittery/ui");
mock.module("../frame/messages", () => ({ useToast: () => toast }));
const router = { history: { block: () => () => {} } };
mock.module("@tanstack/react-router", () => ({ useRouter: () => router }));
const { LeavingProvider, useLeaveCard } = await import("../frame/leaving");
const { TeamRow } = await import("./team-row");

afterEach(cleanup);

const team = { id: "team", name: "Brandt", imageUrl: null } as Parameters<
	typeof TeamRow
>[0]["team"];

test("the form of the Team asks before a change is lost, and not once it is saved", async () => {
	const close = mock(() => {});
	function Row() {
		const leaveCard = useLeaveCard();
		return (
			<TeamRow
				team={team}
				isOpen
				onOpen={() => {}}
				onClose={() => leaveCard(close)}
				onSaved={close}
			/>
		);
	}
	render(
		<LeavingProvider>
			<Row />
		</LeavingProvider>,
		{ wrapper: I18nProvider },
	);
	// The arrow of the phone has the same word.
	const cancel = () =>
		fireEvent.click(screen.getAllByText("Cancel").at(-1) as HTMLElement);
	cancel();
	expect(close).toHaveBeenCalledTimes(1);

	const name = document.getElementById("team-name") as HTMLInputElement;
	fireEvent.change(name, { target: { value: "Vogt" } });
	cancel();
	expect(close).toHaveBeenCalledTimes(1);
	fireEvent.click(screen.getByText("Keep editing"));
	expect(name.value).toBe("Vogt");
	await act(async () => fireEvent.click(screen.getByText("Save")));
	expect(rename).toHaveBeenCalledTimes(1);
	expect(close).toHaveBeenCalledTimes(2);
});
