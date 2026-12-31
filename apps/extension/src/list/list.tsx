/** The list at a field of a website. It runs in a frame there, and the website cannot look into it. */

import "./list.css";
import { wayOf } from "@bittery/app/for-extension";
import type { PageValue } from "@bittery/client-runtime/client";
import { I18nProvider, useI18n } from "@bittery/i18n/react/browser";
import { Button, cn, FoundText, Tile } from "@bittery/ui";
import {
	IconFingerprint,
	IconLock,
	IconSearch,
	IconTriangleAlert,
} from "@bittery/ui/icons";
import { useEffect, useRef, useState } from "react";
import { createRoot } from "react-dom/client";
import { applyTheme } from "@/lib/theme";
import { namesOf } from "@/lib/value-names";
import { EnterSign, RowWords, rowLine, rowLook } from "@/look/row";
import { FaceSign } from "@/look/vault";
import type {
	FromListFrame,
	HelloFrame,
	ListContent,
	ListRow,
	PageRatio,
	PointContent,
	TakeMarked,
} from "@/runtime/list-messages";
import type { SaveContent, SaveFailed } from "@/runtime/save-messages";
import { connectToRuntime, LIST_FRAME_PORT } from "@/runtime/wake";
import { CodeCard } from "./code-card";
import { MoreRow } from "./menu-row";
import { Pointing } from "./pointing";
import { SaveCard } from "./save-card";
import { StrongPassword } from "./strong-password";
import { useSeen } from "./use-seen";

type Say = (message: FromListFrame) => void;
type Content = ListContent | SaveContent | PointContent;

/** Keep the controls in theme without asking the browser to paint behind the rounded corners. */
function look(brightness: HelloFrame["brightness"]): void {
	applyTheme(brightness);
	document.body.style.colorScheme = document.documentElement.style.colorScheme;
	document.documentElement.style.colorScheme = "normal";
}
const root = document.getElementById("root");

/** The page can send messages here too. Only the right id opens something, so a wrong one is no harm. */
let hasAsked = false;
window.addEventListener("message", async ({ data, source }) => {
	const { id, brightness } = Object(data) as Partial<HelloFrame>;
	if (typeof id !== "string" || source !== window.parent || hasAsked) return;
	hasAsked = true;
	look(brightness === "light" || brightness === "dark" ? brightness : null);
	const port = await connectToRuntime(LIST_FRAME_PORT);
	const say: Say = (message) => port.postMessage(message);
	const page = root && createRoot(root);
	let shown: Content | undefined;
	let hasFailed = false;
	let pageRatio: number | undefined;
	port.onMessage.addListener(
		(message: Content | SaveFailed | TakeMarked | PageRatio) => {
			if (message.type === "take")
				return void taken.dispatchEvent(new Event("take"));
			if (message.type === "ratio") pageRatio = message.ratio;
			else {
				hasFailed = message.type === "failed";
				if (message.type !== "failed") shown = message;
			}
			if (shown === undefined) return;
			page?.render(
				<I18nProvider>
					<Frame
						// Something else gets its own time to be seen.
						key={keyOf(shown)}
						content={shown}
						hasFailed={hasFailed}
						pageRatio={pageRatio}
						say={say}
					/>
				</I18nProvider>,
			);
		},
	);
	say({ type: "hello", id });
});

const keyOf = (content: Content): string =>
	content.type === "code"
		? content.step.type
		: content.type === "rows"
			? content.rows.map(({ at }) => at).join()
			: content.type;

/** Somebody pressed Enter in the field, for the row that is marked. */
const taken = new EventTarget();

/** With the keys somebody enters the list, or returns to their choice after a page hint. */
function keepFocus() {
	let choice: HTMLButtonElement | null = null;
	const remember = ({ target }: FocusEvent) => {
		choice =
			target instanceof HTMLButtonElement && target.closest('[role="menu"]')
				? target
				: null;
	};
	const focus = () => {
		if (!document.hasFocus() || document.activeElement !== document.body)
			return;
		if (choice?.isConnected) return choice.focus({ preventScroll: true });
		document
			.querySelector<HTMLElement>("input:checked, input, button:enabled")
			// Whoever presses on something further down still has it under the pointer when they let go.
			?.focus({ preventScroll: document.querySelector(":active") !== null });
	};
	document.addEventListener("focusin", remember);
	window.addEventListener("focus", focus);
	focus();
	return () => {
		document.removeEventListener("focusin", remember);
		window.removeEventListener("focus", focus);
	};
}

function Frame({
	content,
	hasFailed,
	pageRatio,
	say,
}: {
	content: Content;
	hasFailed: boolean;
	pageRatio: number | undefined;
	say: Say;
}) {
	const box = useRef<HTMLDivElement>(null);
	const seen = useSeen(pageRatio);
	useEffect(keepFocus, []);
	useEffect(() => {
		if (!box.current) return;
		const observer = new ResizeObserver(([entry]) => {
			const [size] = entry?.borderBoxSize ?? [];
			if (size) say({ type: "height", height: Math.ceil(size.blockSize) });
			cut();
		});
		/** Whether there is more than somebody sees at once. */
		const cut = () => {
			const it = box.current;
			it?.classList.toggle("is-cut", it.offsetHeight > innerHeight + 1);
		};
		observer.observe(box.current);
		window.addEventListener("resize", cut);
		return () => {
			observer.disconnect();
			window.removeEventListener("resize", cut);
		};
	}, [say]);
	useEffect(() => {
		const take = () => {
			const marked = document.querySelector<HTMLElement>("[data-marked]");
			if (marked && seen.countsKey()) marked.click();
		};
		taken.addEventListener("take", take);
		return () => taken.removeEventListener("take", take);
	}, [seen]);
	const openWindow = () => say({ type: "openWindow" });
	const unlock = () => say({ type: "unlock" });
	return (
		// As high as the frame. In a low window the rest scrolls in it, or the browser would say that some is cut off.
		<div
			className={cn(
				"max-h-dvh overflow-y-auto bg-lift bg-sheet bg-fixed [--row-edge:0.625rem] [scrollbar-color:var(--color-line-strong)_transparent] [scrollbar-width:thin]",
				content.type === "rows" && content.kind === "login" && "scroll-pb-12",
			)}
		>
			<div ref={box} className="p-1.5">
				{content.type === "rows" || content.type === "locked" ? (
					<List
						content={content}
						say={say}
						onOpenWindow={openWindow}
						onUnlock={unlock}
						onNew={seen.renew}
					/>
				) : content.type === "newPassword" ? (
					<StrongPassword
						{...content}
						onUse={(length, symbols) =>
							say({ type: "makePassword", length, symbols })
						}
						onClose={() => say({ type: "close" })}
					/>
				) : content.type === "code" ? (
					<CodeCard
						content={content}
						hasFailed={hasFailed}
						onRead={() => say({ type: "readCode" })}
						onSetUp={(login) => say({ type: "setUpCode", login })}
						onClose={() => say({ type: "close" })}
					/>
				) : content.type === "point" ? (
					<Pointing content={content} onCancel={() => say({ type: "close" })} />
				) : (
					<SaveCard
						content={content}
						hasFailed={hasFailed}
						onAnswer={(answer) => say({ type: "answer", answer })}
						onUnlock={unlock}
						onNew={seen.renew}
					/>
				)}
			</div>
		</div>
	);
}

function List({
	content,
	say,
	onOpenWindow: openWindow,
	onUnlock: unlock,
	onNew,
}: {
	content: Exclude<ListContent, { type: "newPassword" | "code" }>;
	say: Say;
	onOpenWindow: () => void;
	onUnlock: () => void;
	/** There is something else to see now. */
	onNew: () => void;
}) {
	const { m } = useI18n();
	/** Whoever is in here with the keys has a row of their own. */
	const [isInside, setIsInside] = useState(false);
	const more = useRef<HTMLDivElement>(null);
	return (
		<div
			role="menu"
			tabIndex={-1}
			onFocus={() => setIsInside(true)}
			onBlur={() => setIsInside(false)}
			onKeyDown={(event) => {
				if (event.key === "Escape") say({ type: "close" });
				if (event.key !== "ArrowDown" && event.key !== "ArrowUp") return;
				event.preventDefault();
				const buttons = [...document.querySelectorAll("button")];
				const at = buttons.indexOf(document.activeElement as HTMLButtonElement);
				const next = at + (event.key === "ArrowDown" ? 1 : -1);
				if (next < 0) say({ type: "close" });
				else buttons[Math.min(next, buttons.length - 1)]?.focus();
			}}
		>
			{content.type === "rows" ? (
				<>
					{content.rows.map((row) => (
						<Row
							key={row.at}
							isMarked={row.at === content.marked}
							isNext={row.at === content.marked && !isInside}
							row={row}
							query={content.query}
							gives={content.gives}
							endOfSight={() =>
								more.current?.getBoundingClientRect().top ?? innerHeight
							}
							onChoose={() => say({ type: "choose", row: row.at })}
							onNew={onNew}
						/>
					))}
					{content.kind === "login" && (
						// It stays in sight, and has the ground of the list. A line comes with the rows that go below it.
						<div
							ref={more}
							className="sticky bottom-0 -mx-1.5 -mb-1.5 bg-lift bg-sheet bg-fixed px-1.5 pb-1.5 before:absolute before:inset-x-1.5 before:top-0 before:h-px [.is-cut_&]:before:bg-line"
						>
							<MoreRow sign={<IconSearch />} onClick={openWindow}>
								{m.list_other()}
							</MoreRow>
						</div>
					)}
				</>
			) : (
				<div className={cn(rowLine, "pr-2")}>
					<Tile name="" sign={<IconLock />} />
					<b className="min-w-0 flex-1 font-medium text-value leading-5">
						{m.list_locked()}
					</b>
					<Button variant="main" onClick={unlock}>
						{content.biometrics ? (
							<>
								<IconFingerprint />
								{wayOf(content.biometrics, m)}
							</>
						) : (
							m.unlock_action()
						)}
					</Button>
				</div>
			)}
		</div>
	);
}

function Row({
	row: { title, note, vault, losesEncryption },
	query,
	gives,
	isMarked,
	isNext,
	endOfSight,
	onChoose,
	onNew,
}: {
	row: ListRow;
	query: string;
	gives: readonly PageValue[];
	/** Enter in the field takes it. */
	isMarked: boolean;
	isNext: boolean;
	/** What is below it lies under something else, or outside of the frame. */
	endOfSight: () => number;
	onChoose: () => void;
	onNew: () => void;
}) {
	const { m } = useI18n();
	/** Without encryption the first click says so, and only the second one fills in. */
	const [isWarned, setIsWarned] = useState(false);
	return (
		<button
			type="button"
			role="menuitem"
			data-row=""
			data-marked={isMarked || undefined}
			data-on={isNext || undefined}
			onClick={({ currentTarget }) => {
				// The last line says for which address it is, or what goes into the page.
				if (currentTarget.getBoundingClientRect().bottom > endOfSight() + 1)
					currentTarget.scrollIntoView({ block: "end" });
				else if (losesEncryption && !isWarned) setIsWarned(true);
				else return onChoose();
				onNew();
			}}
			className={cn(rowLook, rowLine)}
		>
			<FaceSign vault={vault} look="tile" />
			<RowWords
				title={<FoundText query={query}>{title}</FoundText>}
				note={!isWarned && <FoundText query={query}>{note}</FoundText>}
				className={cn((isWarned || gives.length > 0) && "py-1.75")}
			>
				{isWarned && (
					<span
						role="alert"
						className="block text-pretty text-danger-ink text-small leading-4.25"
					>
						{m.list_no_encryption()}
					</span>
				)}
				{gives.length > 0 && (
					<span className="block text-pretty text-small leading-4.25">
						{m.list_gives({ values: namesOf(gives, m) })}
					</span>
				)}
			</RowWords>
			{losesEncryption && !isWarned && (
				<IconTriangleAlert className="text-symbol" />
			)}
			<span className="hidden group-focus-visible/row:grid group-data-on/row:grid">
				<EnterSign />
			</span>
		</button>
	);
}
