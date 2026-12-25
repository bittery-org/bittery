import { Button } from "@bittery/ui";
import { IconCircleAlert, IconSmartphone } from "@bittery/ui/icons";
import { useState } from "react";
import { useI18n } from "@/providers/i18n-provider";
import type { ListContent } from "@/runtime/list-messages";
import { Failed, Logins } from "./save-card";
import type { Really } from "./use-seen";

/** Sets up the one-time codes that the page shows a QR code for. */
export function CodeCard({
	content: { host, logins, step },
	hasFailed,
	really,
	onRead,
	onSetUp,
	onClose,
}: {
	content: Extract<ListContent, { type: "code" }>;
	hasFailed: boolean;
	really: Really;
	onRead: () => void;
	onSetUp: (login: number) => void;
	onClose: () => void;
}) {
	const { m } = useI18n();
	const [login, setLogin] = useState(
		step.type === "confirm" ? step.chosen : null,
	);
	const [only] = logins;
	if (step.type !== "confirm")
		return (
			<div
				role="menu"
				tabIndex={-1}
				onKeyDown={({ key }) => {
					if (key === "Escape" || key === "ArrowUp") onClose();
				}}
			>
				<button
					type="button"
					role="menuitem"
					onClick={really(onRead)}
					className="flex min-h-12 w-full items-center gap-2.5 rounded-in px-2 text-left outline-none hover:bg-hover focus-visible:bg-hover"
				>
					<span className="grid size-8 shrink-0 place-items-center rounded-in bg-quiet text-brand">
						<IconSmartphone />
					</span>
					<span className="min-w-0 flex-1">
						<span className="block truncate font-medium text-row leading-5">
							{m.code_set_up()}
						</span>
						{logins.length === 1 && only && (
							<span className="block truncate text-ink-soft text-small leading-4.5">
								{m.code_for({ name: only.userName || only.title })}
							</span>
						)}
					</span>
				</button>
				<p
					role={step.type === "notFound" ? "alert" : undefined}
					className="flex items-center gap-2 px-2 pt-1 pb-1.5 text-ink-soft text-small"
				>
					{step.type === "notFound" && (
						<IconCircleAlert className="size-4 shrink-0 text-symbol" />
					)}
					{step.type === "notFound" ? m.code_not_found() : m.code_how()}
				</p>
			</div>
		);
	const others = logins[login ?? -1]?.otherPeople ?? 0;
	return (
		<div data-testid="code-card" className="p-2">
			<h1 className="font-semibold text-value">{m.code_title()}</h1>
			<p className="truncate text-ink-soft text-small">{host}</p>
			<div className="mt-2 text-small">
				<Logins
					legend={m.code_goes_to()}
					logins={logins}
					chosen={login}
					onChoose={setLogin}
				/>
				<p className="mt-2 text-pretty text-ink-soft">{m.code_text()}</p>
				{others > 0 && (
					<p className="mt-1.5">{m.save_change_people({ count: others })}</p>
				)}
			</div>
			{hasFailed && <Failed />}
			<div className="mt-3 flex justify-end gap-1.5">
				<Button variant="quiet" size="big" onClick={really(onClose)}>
					{m.save_not_now()}
				</Button>
				<Button
					variant="main"
					size="big"
					disabled={login === null}
					onClick={really(() => login !== null && onSetUp(login))}
				>
					{m.code_action()}
				</Button>
			</div>
		</div>
	);
}
