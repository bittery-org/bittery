/** The list at a field of a website. It runs in a frame there, and the website cannot look into it. */

import "./list.css";
import { VaultSign, wayOf } from "@bittery/app/for-extension";
import type { PageValue } from "@bittery/client-runtime/client";
import { Button, cn, type SignColor } from "@bittery/ui";
import {
	IconFingerprint,
	IconLock,
	IconSearch,
	IconTriangleAlert,
} from "@bittery/ui/icons";
import {
	type ReactNode,
	useEffect,
	useEffectEvent,
	useRef,
	useState,
} from "react";
import { createRoot } from "react-dom/client";
import { applyTheme } from "@/lib/theme";
import { namesOf } from "@/lib/value-names";
import { I18nProvider, useI18n } from "@/providers/i18n-provider";
import type {
	FromListFrame,
	ListContent,
	ListRow,
	PointContent,
	TakeMarked,
} from "@/runtime/list-messages";
import type { SaveContent, SaveFailed } from "@/runtime/save-messages";
import { connectToRuntime, LIST_FRAME_PORT } from "@/runtime/wake";
import { CodeCard } from "./code-card";
import { Pointing } from "./pointing";
import { SaveCard } from "./save-card";
import { StrongPassword } from "./strong-password";
import { type Really, useSeen } from "./use-seen";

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
	port.onMessage.addListener((message: Content | SaveFailed | TakeMarked) => {
		if (message.type === "take")
			return void taken.dispatchEvent(new Event("take"));
		const hasFailed = message.type === "failed";
		if (message.type !== "failed") shown = message;
		if (shown === undefined) return;
		page?.render(
			<I18nProvider>
				<Frame
					// Something else gets its own time to be seen.
					key={keyOf(shown)}
					content={shown}
					hasFailed={hasFailed}
					say={say}
				/>
			</I18nProvider>,
		);
	});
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
	say,
}: {
	content: Content;
	hasFailed: boolean;
	say: Say;
}) {
	const box = useRef<HTMLDivElement>(null);
	/** As high as the frame. In a low window the rest of the box scrolls in it, and nobody presses that. */
	const sight = useRef<HTMLDivElement>(null);
	const isSeen = useSeen(sight);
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
	/** Only what a person did themselves, and only once they could see what it is. */
	const really =
		(act: () => void) =>
		({ nativeEvent }: { nativeEvent: Event }) => {
			if (nativeEvent.isTrusted && isSeen(nativeEvent)) act();
		};
	const openWindow = () => say({ type: "openWindow" });
	const unlock = () => say({ type: "unlock" });
	const isMarkedSeen = () => isSeen(new Event("take"));
	return (
		<div ref={sight} className="max-h-dvh overflow-y-auto">
			<div ref={box} className="bg-paper p-1 dark:bg-page">
				{content.type === "rows" ||
				content.type === "locked" ||
				content.type === "similar" ? (
					<List
						content={content}
						really={really}
						isMarkedSeen={isMarkedSeen}
						say={say}
						onOpenWindow={really(openWindow)}
						onUnlock={really(unlock)}
					/>
				) : content.type === "newPassword" ? (
					<StrongPassword
						{...content}
						really={really}
						onUse={(length, symbols) =>
							say({ type: "makePassword", length, symbols })
						}
						onClose={() => say({ type: "close" })}
					/>
				) : content.type === "code" ? (
					<CodeCard
						content={content}
						hasFailed={hasFailed}
						really={really}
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
						really={really}
						onAnswer={(answer) => say({ type: "answer", answer })}
						onUnlock={unlock}
					/>
				)}
			</div>
		</div>
	);
}

function List({
	content,
	really,
	isMarkedSeen,
	say,
	onOpenWindow: openWindow,
	onUnlock: unlock,
}: {
	content: Exclude<ListContent, { type: "newPassword" | "code" }>;
	really: Really;
	isMarkedSeen: () => boolean;
	say: Say;
	onOpenWindow: (event: { nativeEvent: Event }) => void;
	onUnlock: (event: { nativeEvent: Event }) => void;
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
							isMarkedSeen={isMarkedSeen}
							row={row}
							gives={content.gives}
							really={really}
							onChoose={() => say({ type: "choose", row: row.at })}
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
				<Say
					sign={
						content.type === "locked" ? (
							<IconLock />
						) : (
							<IconTriangleAlert
								className={cn(content.isSuspicious && "text-danger-ink")}
							/>
						)
					}
					action={
						content.type !== "locked" ? (
							m.list_look()
						) : content.biometrics ? (
							<>
								<IconFingerprint />
								{wayOf(content.biometrics, m)}
							</>
						) : (
							m.unlock_action()
						)
					}
					onAct={content.type === "locked" ? unlock : openWindow}
				>
					{content.type === "locked"
						? m.list_locked()
						: content.isSuspicious
							? m.window_fake_title()
							: m.window_other_title()}
				</Say>
			)}
		</div>
	);
}

function Row({
	row: { title, note, vault, losesEncryption },
	gives,
	isMarked,
	isMarkedSeen,
	really,
	onChoose,
}: {
	row: ListRow;
	gives: readonly PageValue[];
	isMarked: boolean;
	isMarkedSeen: () => boolean;
	really: Really;
	onChoose: () => void;
}) {
	const { m } = useI18n();
	/** Without encryption the first click says so, and only the second one fills in. */
	const [isWarned, setIsWarned] = useState(false);
	const act = () =>
		losesEncryption && !isWarned ? setIsWarned(true) : onChoose();
	const take = useEffectEvent(() => {
		if (isMarkedSeen()) act();
	});
	useEffect(() => {
		if (!isMarked) return;
		const listen = () => take();
		taken.addEventListener("take", listen);
		return () => taken.removeEventListener("take", listen);
	}, [isMarked]);
	return (
		<button
			type="button"
			role="menuitem"
			data-marked={isMarked || undefined}
			onClick={really(act)}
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

function Say({
	sign,
	action,
	onAct,
	children,
}: {
	sign: ReactNode;
	action: ReactNode;
	onAct: (event: { nativeEvent: Event }) => void;
	children: ReactNode;
}) {
	return (
		<div className="flex min-h-12 items-center gap-2.5 px-2.5">
			{sign}
			<span className="min-w-0 flex-1 font-medium text-row">{children}</span>
			<Button variant="main" onClick={onAct}>
				{action}
			</Button>
		</div>
	);
}
