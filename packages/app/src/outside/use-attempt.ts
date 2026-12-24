import { useCallback, useRef, useState } from "react";

/**
 * One request at a time, and whether it is under way. Unlike a mutation it keeps neither what it was
 * given nor what came back, because here that is a password or a key.
 */
export function useAttempt() {
	const [isRunning, setIsRunning] = useState(false);
	const running = useRef(false);
	const run = useCallback(async (work: () => Promise<void>) => {
		if (running.current) return;
		running.current = true;
		setIsRunning(true);
		try {
			await work();
		} finally {
			running.current = false;
			setIsRunning(false);
		}
	}, []);
	return { isRunning, run };
}
