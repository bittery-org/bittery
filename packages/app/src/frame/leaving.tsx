import { useI18n } from "@bittery/i18n/react";
import { isLayerOpen, Question } from "@bittery/ui";
import {
	type BlockerFn,
	type RouterHistory,
	useRouter,
} from "@tanstack/react-router";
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
	/** It goes on while another card is open, and only ends with the page. */
	isOfPage?: boolean;
	/** Somebody has said that they give it up. A Lock takes the page away without that. */
	onLeave?: () => void;
}

interface Leaving {
	/** Does what somebody wants, and asks first if they would lose something with it. */
	leave: (go: () => void) => void;
	/** The same for a card that closes while the page stays. */
	leaveCard: (go: () => void) => void;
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
export const useLeaveCard = () => useLeaving().leaveCard;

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

/** For a form that changes something: what somebody has changed, by its name. */
export function useChangeLoss(
	changed: string | false | undefined,
	onLeave?: () => void,
) {
	const { m } = useI18n();
	useLoss(
		changed
			? {
					title: m.form_leave_title(),
					text: m.form_leave_text({ title: changed }),
					leave: m.form_leave(),
					stay: m.form_stay(),
					onLeave,
				}
			: null,
	);
}

/** The same for a new Item. `onLeave` gives up what is kept of it besides the form. */
export function useNewItemLoss(isChanged: boolean, onLeave: () => void) {
	const { m } = useI18n();
	useLoss(
		isChanged
			? {
					title: m.form_new_leave_title(),
					text: m.form_new_leave_text(),
					leave: m.form_leave(),
					stay: m.form_stay(),
					onLeave,
				}
			: null,
	);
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
	return <LeaveQuestions history={history}>{children}</LeaveQuestions>;
}

/** The small window has the same questions, and no router. */
export function LeaveQuestions({
	children,
	history,
}: {
	children: ReactNode;
	history?: RouterHistory;
}) {
	const [question, setQuestion] = useState<{
		loss: Loss;
		answer: (isLeaving: boolean) => void;
	} | null>(null);
	const leaving = useMemo((): Leaving => {
		const losses: Leaving["losses"] = new Set();
		const askFor = (go: () => void, counts?: Counts) => {
			const loss = findLosses(losses, counts)[0];
			if (!loss) return go();
			setQuestion({
				loss,
				answer: (isLeaving) => {
					if (!isLeaving) return;
					giveUp(losses, counts);
					go();
				},
			});
		};
		return {
			losses,
			steps: [],
			leave: (go) => askFor(go),
			leaveCard: (go) => askFor(go, isOfCard),
		};
	}, []);

	useEffect(() => {
		const { losses, steps } = leaving;
		return history?.block({
			enableBeforeUnload: () => findLosses(losses).length > 0,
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
				}
				// The page stays, and what goes on there. Only its card closes.
				const isBackHere =
					action === "BACK" &&
					currentLocation.pathname === nextLocation.pathname;
				const counts = isBackHere ? isOfCard : undefined;
				const loss = findLosses(losses, counts)[0];
				if (!loss) return false;
				return new Promise((resolve) =>
					setQuestion({
						loss,
						answer: (isLeaving) => {
							if (isLeaving) giveUp(losses, counts);
							resolve(!isLeaving);
						},
					}),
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

type Counts = (loss: Loss) => boolean;
const isOfCard: Counts = ({ isOfPage = false }) => !isOfPage;

const findLosses = (losses: Leaving["losses"], counts: Counts = () => true) =>
	[...losses]
		.map((loss) => loss())
		.filter((loss): loss is Loss => loss !== null && counts(loss));

/** One question is about all of it. */
function giveUp(losses: Leaving["losses"], counts?: Counts) {
	for (const { onLeave } of findLosses(losses, counts)) onLeave?.();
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
