/** The list at a field of a website. It runs in a frame there, and the website cannot look into it. */

import "./list.css";
import { VaultSign, wayOf } from "@bittery/app/for-extension";
import type { PageValue } from "@bittery/client-runtime/client";
import { I18nProvider, useI18n } from "@bittery/i18n/react/browser";
import { Button, cn, type SignColor } from "@bittery/ui";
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
import type {
	FromListFrame,
	ListContent,
	ListRow,
	PageRatio,
	PointContent,
	TakeMarked,
} from "@/runtime/list-messages";
import type { SaveContent, SaveFailed } from "@/runtime/save-messages";
import { connectToRuntime, LIST_FRAME_PORT } from "@/runtime/wake";
import { CodeCard } from "./code-card";
import { Pointing } from "./pointing";
import { SaveCard } from "./save-card";
import { StrongPassword } from "./strong-password";
import { useSeen } from "./use-seen";

type Say = (message: FromListFrame) => void;
type Content = ListContent | SaveContent | PointContent;

applyTheme();
// The website behind it decides about the ground.
document.documentElement.style.colorScheme = "normal";
const root = document.getElementById("root");

/** The page can send messages here too. Only the right id opens something, so a wrong one is no harm. */
let hasAsked = false;
window.addEventListener("message", async ({ data, source }) => {
	if (typeof data !== "string" || source !== window.parent || hasAsked) return;
	hasAsked = true;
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
	say({ type: "hello", id: data });
});

const keyOf = (content: Content): string =>
	content.type === "code"
		? content.step.type
		: content.type === "rows"
			? content.rows.map(({ at }) => at).join()
			: content.type;

/** Somebody pressed Enter in the field, for the row that is marked. */
const taken = new EventTarget();

/** With the keys somebody comes from the field into the list. */
function focusFirst() {
	if (document.hasFocus() && document.activeElement === document.body)
		document
			.querySelector<HTMLElement>("input:checked, input, button:enabled")
			?.focus();
}
window.addEventListener("focus", focusFirst);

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
	// Whoever was in here with the keys goes on in what stands here now.
	useEffect(focusFirst, []);
	useEffect(() => {
		if (!box.current) return;
		const observer = new ResizeObserver(([entry]) => {
			const [size] = entry?.borderBoxSize ?? [];
			if (size) say({ type: "height", height: Math.ceil(size.blockSize) });
		});
		observer.observe(box.current);
		return () => observer.disconnect();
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
		<div className="max-h-dvh overflow-y-auto">
			<div ref={box} className="bg-paper p-1 dark:bg-page">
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
	return (
		<div
			role="menu"
			tabIndex={-1}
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
							row={row}
							gives={content.gives}
							onChoose={() => say({ type: "choose", row: row.at })}
							onNew={onNew}
						/>
					))}
					{content.kind === "login" && (
						<Button
							variant="quiet"
							onClick={openWindow}
							className="my-0.5 w-full justify-start"
						>
							<IconSearch />
							{m.list_other()}
						</Button>
					)}
				</>
			) : (
				<div className="flex min-h-12 items-center gap-2.5 px-2.5">
					<IconLock />
					<span className="min-w-0 flex-1 font-medium text-row">
						{m.list_locked()}
					</span>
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
	gives,
	isMarked,
	onChoose,
	onNew,
}: {
	row: ListRow;
	gives: readonly PageValue[];
	isMarked: boolean;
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
			data-marked={isMarked || undefined}
			onClick={({ currentTarget }) => {
				// The last line says for which address it is, or what goes into the page.
				if (currentTarget.getBoundingClientRect().bottom > innerHeight + 1)
					currentTarget.scrollIntoView({ block: "end" });
				else if (losesEncryption && !isWarned) setIsWarned(true);
				else return onChoose();
				onNew();
			}}
			className="flex min-h-12 w-full items-center gap-2.5 rounded-in px-2 text-left outline-none hover:bg-hover focus-visible:bg-hover focus-visible:shadow-ring in-[[role=menu]:not(:focus-within)]:data-marked:bg-hover"
		>
			<VaultSign
				vault={{ ...vault, color: vault.color as SignColor }}
				look="tile"
			/>
			<span className="min-w-0 flex-1">
				<span className="block truncate font-medium text-row leading-5">
					{title}
				</span>
				<span
					role={isWarned ? "alert" : undefined}
					className={cn(
						"block truncate text-ink-soft text-small leading-4.5",
						isWarned && "text-danger-ink",
					)}
				>
					{isWarned ? m.list_no_encryption() : note}
				</span>
				{gives.length > 0 && (
					<span className="block pb-1 text-pretty text-small leading-4.5">
						{m.list_gives({ values: namesOf(gives, m) })}
					</span>
				)}
			</span>
			{losesEncryption && <IconTriangleAlert className="size-4 text-symbol" />}
		</button>
	);
}
