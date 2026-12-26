import { useI18n } from "@bittery/i18n/react";
import { Button } from "@bittery/ui";
import { IconCircleAlert, IconSmartphone } from "@bittery/ui/icons";
import { useState } from "react";
import type { ListContent } from "@/runtime/list-messages";
import { MenuRow } from "./menu-row";
import { Failed, Logins, OtherPeople } from "./save-card";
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
				<MenuRow
					sign={<IconSmartphone />}
					signColor="text-brand"
					title={m.code_set_up()}
					note={
						logins.length === 1 &&
						only &&
						m.code_for({ name: only.userName || only.title })
					}
					onClick={really(onRead)}
				/>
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
	return (
		// biome-ignore lint/a11y/noStaticElementInteractions: the key belongs to the buttons inside
		<div
			data-testid="code-card"
			className="p-2"
			onKeyDown={({ key }) => {
				if (key === "Escape") onClose();
			}}
		>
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
				<OtherPeople count={logins[login ?? -1]?.otherPeople} />
			</div>
			{hasFailed && <Failed />}
			<div className="mt-3 flex flex-wrap justify-end gap-1.5">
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
