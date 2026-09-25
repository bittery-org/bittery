import { useRuntimeSession } from "@bittery/client-runtime/react";
import { useCallback, useEffect, useMemo, useState } from "react";

const DISMISSED_PREFIX = "onboarding.import.dismissed.";
const COMPLETED_PREFIX = "onboarding.import.completed.";

function getScopedKey(prefix: string, accountId: string): string {
	return `${prefix}${accountId}`;
}

function readLocalFlag(key: string): boolean {
	if (typeof window === "undefined") {
		return false;
	}
	return window.localStorage.getItem(key) === "1";
}

function writeLocalFlag(key: string, value: boolean): void {
	if (typeof window === "undefined") {
		return;
	}
	if (value) {
		window.localStorage.setItem(key, "1");
		return;
	}
	window.localStorage.removeItem(key);
}

export function useImportOnboardingState() {
	// Scoped to the unlocked Runtime Account, which is known offline; the flags are
	// Device-local presentation state, never Server state.
	const session = useRuntimeSession();
	const accountId = session.state === "unlocked" ? session.accountId : null;

	const [isDismissed, setIsDismissed] = useState(false);
	const [isCompleted, setIsCompleted] = useState(false);

	const dismissedKey = useMemo(
		() => (accountId ? getScopedKey(DISMISSED_PREFIX, accountId) : null),
		[accountId],
	);
	const completedKey = useMemo(
		() => (accountId ? getScopedKey(COMPLETED_PREFIX, accountId) : null),
		[accountId],
	);

	useEffect(() => {
		if (!dismissedKey || !completedKey) {
			setIsDismissed(false);
			setIsCompleted(false);
			return;
		}
		setIsDismissed(readLocalFlag(dismissedKey));
		setIsCompleted(readLocalFlag(completedKey));
	}, [dismissedKey, completedKey]);

	const markDismissed = useCallback(() => {
		if (!dismissedKey) {
			return;
		}
		writeLocalFlag(dismissedKey, true);
		setIsDismissed(true);
	}, [dismissedKey]);

	const markCompleted = useCallback(() => {
		if (!completedKey) {
			return;
		}
		writeLocalFlag(completedKey, true);
		setIsCompleted(true);
	}, [completedKey]);

	const clearDismissed = useCallback(() => {
		if (!dismissedKey) {
			return;
		}
		writeLocalFlag(dismissedKey, false);
		setIsDismissed(false);
	}, [dismissedKey]);

	return {
		accountId,
		isReady: !!accountId,
		isDismissed,
		isCompleted,
		showCard: !!accountId && !isDismissed && !isCompleted,
		markDismissed,
		markCompleted,
		clearDismissed,
	};
}
