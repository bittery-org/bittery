import { useI18n } from "@bittery/i18n/react";
import { IconCircleAlert, IconSmartphone } from "@bittery/ui/icons";
import { useState } from "react";
import type { ListContent } from "@/runtime/list-messages";
import { MenuRow } from "./menu-row";
import { About, Logins, Question, useOthers } from "./question";

/** Sets up the one-time codes that the page shows a QR code for. */
export function CodeCard({
	content: { host, logins, step },
	hasFailed,
	onRead,
	onSetUp,
	onClose,
}: {
	content: Extract<ListContent, { type: "code" }>;
	hasFailed: boolean;
	onRead: () => void;
	onSetUp: (login: number) => void;
	onClose: () => void;
}) {
	const { m } = useI18n();
	const [login, setLogin] = useState(
		step.type === "confirm" ? step.chosen : null,
	);
	const others = useOthers(logins[login ?? -1]);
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
					title={m.code_set_up()}
					note={
						logins.length === 1 &&
						only &&
						m.code_for({ name: only.userName || only.title })
					}
					onClick={onRead}
				/>
				<p
					role={step.type === "notFound" ? "alert" : undefined}
					className="flex gap-2 text-pretty px-(--row-edge) pt-0.5 pb-2.5 text-ink-soft text-small leading-4.5"
				>
					{step.type === "notFound" && (
						<IconCircleAlert className="mt-px text-symbol" />
					)}
					{step.type === "notFound" ? m.code_not_found() : m.code_how()}
				</p>
			</div>
		);
	return (
		<Question
			title={m.code_title()}
			testId="code-card"
			hasFailed={hasFailed}
			{...(logins.length === 1
				? { words: `${m.code_text()} ${others}` }
				: { host, line: others || m.code_goes_to() })}
			action={{
				word: m.code_action(),
				onClick: login === null ? undefined : () => onSetUp(login),
			}}
			onNotNow={onClose}
		>
			{logins.length === 1 && only ? (
				<About host={host} userName={only.userName} login={only} />
			) : (
				<Logins
					legend={m.code_goes_to()}
					logins={logins}
					chosen={login}
					onChoose={setLogin}
				/>
			)}
		</Question>
	);
}
