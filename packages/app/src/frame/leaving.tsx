import { isLayerOpen, Question } from "@bittery/ui";
import { type BlockerFn, useRouter } from "@tanstack/react-router";
import {
	createContext,
	type ReactNode,
	useContext,
	useEffect,
	useEffectEvent,
	useMemo,
	useState,
} from "react";

/** What somebody would lose, and how Bittery asks about it. */
interface Loss {
	title: string;
	text: string;
	leave: string;
	stay: string;
}

interface Leaving {
	/** Does what somebody wants, and asks first if they would lose something with it. */
	leave: (go: () => void) => void;
	losses: Set<() => Loss | null>;
	/** What the back button of the browser closes, the last one first. */
	steps: (() => void)[];
}

const LeavingContext = createContext<Leaving | null>(null);

function useLeaving(): Leaving {
	const leaving = useContext(LeavingContext);
	if (!leaving) throw new Error("A page needs a LeavingProvider above it.");
	return leaving;
}

export const useLeave = () => useLeaving().leave;

/**
 * As long as there is something to lose, Bittery asks, whichever way somebody leaves. A function answers
 * at that moment, for whoever is not drawn again with each letter.
 */
export function useLoss(loss: Loss | null | (() => Loss | null)) {
	const { losses } = useLeaving();
	const current = useEffectEvent(() =>
		typeof loss === "function" ? loss() : loss,
	);
	useEffect(() => {
		const entry = () => current();
		losses.add(entry);
		return () => {
			losses.delete(entry);
		};
	}, [losses]);
}

/**
 * For what lies on a page and has no address of its own: the back button of the browser closes it. A
 * dialog needs no step, because back does the same as Escape there.
 */
export function useBackStep(isOpen: boolean, goBack: () => void) {
	const { steps } = useLeaving();
	const step = useEffectEvent(goBack);
	useEffect(() => {
		if (!isOpen) return;
		const entry = () => step();
		steps.push(entry);
		return () => {
			steps.splice(steps.indexOf(entry), 1);
		};
	}, [isOpen, steps]);
}

/**
 * The X, Escape, a click beside and the back button of the browser do the same: they close what was
 * opened last, and nothing that somebody wrote is lost by accident.
 */
export function LeavingProvider({ children }: { children: ReactNode }) {
	const { history } = useRouter();
	const [question, setQuestion] = useState<{
		loss: Loss;
		answer: (isLeaving: boolean) => void;
	} | null>(null);
	const leaving = useMemo((): Leaving => {
		const losses: Leaving["losses"] = new Set();
		return {
			losses,
			steps: [],
			leave: (go) => {
				const loss = findLoss(losses);
				if (!loss) return go();
				setQuestion({ loss, answer: (isLeaving) => isLeaving && go() });
			},
		};
	}, []);

	useEffect(() => {
		const { losses, steps } = leaving;
		return history.block({
			enableBeforeUnload: () => findLoss(losses) !== null,
			blockerFn: ({
				action,
				currentLocation,
				nextLocation,
			}: Parameters<BlockerFn>[0]) => {
				if (action === "BACK") {
					if (isLayerOpen()) {
						pressEscape();
						return true;
					}
					const goBack = steps.at(-1);
					if (goBack) {
						goBack();
						return true;
					}
					// The page stays, and what somebody has on it.
					if (currentLocation.pathname === nextLocation.pathname) return false;
				}
				const loss = findLoss(losses);
				if (!loss) return false;
				return new Promise((resolve) =>
					setQuestion({ loss, answer: (isLeaving) => resolve(!isLeaving) }),
				);
			},
		});
	}, [history, leaving]);

	return (
		<LeavingContext.Provider value={leaving}>
			{children}
			<LossQuestion
				loss={question?.loss ?? null}
				onAnswer={(isLeaving) => {
					setQuestion(null);
					question?.answer(isLeaving);
				}}
			/>
		</LeavingContext.Provider>
	);
}

function findLoss(losses: Leaving["losses"]): Loss | null {
	for (const loss of losses) {
		const found = loss();
		if (found) return found;
	}
	return null;
}

function LossQuestion({
	loss,
	onAnswer,
}: {
	loss: Loss | null;
	onAnswer: (isLeaving: boolean) => void;
}) {
	// The words stay while the question goes away.
	const [last, setLast] = useState(loss);
	if (loss && loss !== last) setLast(loss);
	return (
		<Question
			open={loss !== null}
			onOpenChange={(open) => !open && onAnswer(false)}
			title={last?.title}
			description={last?.text}
			cancelLabel={last?.stay}
			confirmLabel={last?.leave ?? ""}
			isDangerous
			staysOpen
			testId="loss-question"
			onConfirm={() => onAnswer(true)}
		/>
	);
}

/** A menu, a dialog and a question each close themselves, and know best how. */
const pressEscape = () =>
	(document.activeElement ?? document.body).dispatchEvent(
		new KeyboardEvent("keydown", {
			key: "Escape",
			bubbles: true,
			cancelable: true,
		}),
	);
