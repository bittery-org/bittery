/** Every test ends after five seconds. */
const LIMIT_MS = 4_000;

/**
 * Looks again and again until something is there, however slow the computer is, and answers it. A fixed time is
 * only for what does not happen.
 */
export async function until<Value>(
	look: () => Value | undefined | null | false | 0,
): Promise<Value> {
	for (const start = performance.now(); ; ) {
		const found = look();
		if (found) return found;
		if (performance.now() - start > LIMIT_MS)
			throw new Error(`It did not happen in ${LIMIT_MS} ms.`);
		await new Promise((resolve) => setTimeout(resolve, 1));
	}
}
