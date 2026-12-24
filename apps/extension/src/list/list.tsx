/** The list at a field of a website. It runs in a frame there, and the website cannot look into it. */

import "./list.css";
import { VaultSign } from "@bittery/app/for-extension";
import { Button, cn, type SignColor } from "@bittery/ui";
import { IconLock, IconSearch, IconTriangleAlert } from "@bittery/ui/icons";
import { type ReactNode, useEffect, useRef, useState } from "react";
import { createRoot } from "react-dom/client";
import { applyEarlyTheme } from "@/lib/theme";
import { I18nProvider, useI18n } from "@/providers/i18n-provider";
import type {
	FromListFrame,
	ListContent,
	ListRow,
} from "@/runtime/list-messages";
import { connectToRuntime, LIST_FRAME_PORT } from "@/runtime/wake";
import { useSeen } from "./use-seen";

type Say = (message: FromListFrame) => void;

applyEarlyTheme();
const root = document.getElementById("root");

/** The page can send messages here too. Only the right id opens something, so a wrong one is no harm. */
let hasAsked = false;
window.addEventListener("message", async ({ data, source }) => {
	if (typeof data !== "string" || source !== window.parent || hasAsked) return;
	hasAsked = true;
	const port = await connectToRuntime(LIST_FRAME_PORT);
	const say: Say = (message) => port.postMessage(message);
	port.onMessage.addListener((content: ListContent) => {
		if (root)
			createRoot(root).render(
				<I18nProvider>
					<List content={content} say={say} />
				</I18nProvider>,
			);
	});
	say({ type: "hello", id: data });
});

/** With the keys somebody comes from the field into the list. */
window.addEventListener("focus", () => {
	if (document.activeElement === document.body)
		document.querySelector("button")?.focus();
});

function List({ content, say }: { content: ListContent; say: Say }) {
	const { m } = useI18n();
	const box = useRef<HTMLDivElement>(null);
	const isSeen = useSeen(box);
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
	const openWindow = really(() => say({ type: "openWindow" }));
	return (
		<div
			ref={box}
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
			className="bg-paper p-1"
		>
			{content.type === "rows" ? (
				<>
					{content.rows.map((row, at) => (
						<Row
							key={at}
							row={row}
							isFirst={at === 0}
							really={really}
							onChoose={() => say({ type: "choose", row: at })}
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
					action={content.type === "locked" ? m.unlock_action() : m.list_look()}
					onAct={openWindow}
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
	isFirst,
	really,
	onChoose,
}: {
	row: ListRow;
	isFirst: boolean;
	really: (act: () => void) => (event: { nativeEvent: Event }) => void;
	onChoose: () => void;
}) {
	const { m } = useI18n();
	/** Without encryption the first click says so, and only the second one fills in. */
	const [isWarned, setIsWarned] = useState(false);
	return (
		<button
			type="button"
			role="menuitem"
			data-first={isFirst || undefined}
			onClick={really(() =>
				losesEncryption && !isWarned ? setIsWarned(true) : onChoose(),
			)}
			className="flex min-h-12 w-full items-center gap-2.5 rounded-in px-2 text-left outline-none hover:bg-hover focus-visible:bg-hover"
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
	action: string;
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
