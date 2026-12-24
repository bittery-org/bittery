import { RuntimeRequestError } from "@bittery/client-runtime/client";
import { useEffect, useEffectEvent, useState } from "react";

/** How long the Server wants to be left alone after too many tries, if it says so. */
export const pauseAfter = (error: unknown): number | null =>
	error instanceof RuntimeRequestError && error.teamPageProblem?.status === 429
		? error.teamPageProblem.retryAfterSeconds
		: null;

/** A pause that counts itself down. The clock decides, because a page in the background sleeps. */
export function usePause(onOver: () => void) {
	const [pause, setPause] = useState({ until: 0, secondsLeft: 0 });
	const over = useEffectEvent(onOver);
	const { until } = pause;
	useEffect(() => {
		if (until === 0) return;
		const clock = setInterval(() => {
			const secondsLeft = Math.ceil((until - Date.now()) / 1000);
			if (secondsLeft > 0) return setPause({ until, secondsLeft });
			setPause({ until: 0, secondsLeft: 0 });
			over();
		}, 250);
		return () => clearInterval(clock);
	}, [until]);
	return {
		secondsLeft: pause.secondsLeft,
		start: (seconds: number) =>
			setPause({ until: Date.now() + seconds * 1000, secondsLeft: seconds }),
	};
}
