import { useLocation, useNavigate, useRouter } from "@tanstack/react-router";

declare module "@tanstack/react-router" {
	interface HistoryState {
		/** Which step of a page before the app this is. Never what somebody wrote there. */
		step?: string;
	}
}

/**
 * Each step is an entry in the history of the browser, so its back button leads to the step before.
 * Only the name of the step stands there: whoever comes back after a reload has lost the answers, and
 * the page begins at the start again.
 */
export function useStep<Step extends string>(
	steps: readonly Step[],
	isReachable: (step: Step) => boolean,
) {
	const named = useLocation({ select: ({ state }) => state.step });
	const navigate = useNavigate();
	const { history } = useRouter();
	const step = steps.find((each) => each === named);
	return {
		step: step !== undefined && isReachable(step) ? step : (steps[0] as Step),
		goTo: (next: Step) =>
			void navigate({
				to: ".",
				search: true,
				hash: true,
				state: (state) => ({ ...state, step: next }),
			}),
		goBack: () => history.back(),
	};
}
