import { useI18n } from "@bittery/i18n/react";
import { readServerAddress } from "@bittery/shared/server-address";
import { Button, Field, Input } from "@bittery/ui";
import {
	IconFileText,
	IconLock,
	IconMail,
	IconSmartphone,
	IconTerminal,
} from "@bittery/ui/icons";
import { type ReactNode, useState } from "react";
import { MessagePage } from "./message-page";
import { OutsideForm } from "./outside-page";
import { useAttempt } from "./use-attempt";

/** Why the address that somebody came with does not open the Server. */
export type ClosedBecause = "missing" | "cutOff" | "refused";

/**
 * The Server answers only people who have its whole address. This page is the same for everybody and says
 * nothing about anybody. It takes the address and names the places where people find it.
 */
export function ClosedServerPage({
	because,
	url,
	onOpen,
}: {
	because: ClosedBecause;
	/** The Server that this page belongs to. */
	url: string;
	/** Answers whether the secret part was the right one. Whoever it lets in leaves this page. */
	onOpen: (secret: string, invitationToken: string | null) => Promise<boolean>;
}) {
	const { m } = useI18n();
	const opening = useAttempt();
	const [address, setAddress] = useState("");
	const [problem, setProblem] = useState<string>();
	const open = () =>
		opening.run(async () => {
			const typed = readServerAddress(address);
			if (typed === null || typed.secret === null)
				return setProblem(
					typed?.hasSecondPart ? m.closed_cut_off() : m.closed_part_missing(),
				);
			// Its secret part is nothing for this Server.
			if (typed.url !== url)
				return setProblem(
					m.closed_other_server({ host: new URL(typed.url).host }),
				);
			try {
				if (!(await onOpen(typed.secret, typed.invitationToken)))
					setProblem(m.closed_refused());
			} catch {
				setProblem(m.error_no_answer());
			}
		});
	return (
		<MessagePage
			sign={<IconLock />}
			title={m.closed_title()}
			text={
				because === "missing"
					? m.closed_text_missing()
					: because === "cutOff"
						? m.closed_text_cut_off()
						: m.closed_text_refused()
			}
		>
			<OutsideForm onSubmit={open} testId="closed-form">
				<Field label={m.closed_address()} error={problem} isTall>
					<Input
						id="address"
						inputMode="url"
						autoCapitalize="off"
						autoComplete="off"
						spellCheck={false}
						placeholder={m.closed_placeholder({ host: new URL(url).host })}
						value={address}
						onValueChange={(next) => {
							setProblem(undefined);
							setAddress(next);
						}}
					/>
				</Field>
				<Button
					type="submit"
					variant="main"
					size="wide"
					busy={opening.isRunning && m.closed_opening()}
				>
					{m.closed_open()}
				</Button>
			</OutsideForm>
			<h2 className="mt-7 mb-2 text-ink-quiet text-small">
				{m.closed_where()}
			</h2>
			<ul className="grid gap-2 text-ink-soft text-small leading-5">
				<Place sign={<IconMail />}>{m.closed_where_invitation()}</Place>
				<Place sign={<IconFileText />}>{m.closed_where_kit()}</Place>
				<Place sign={<IconSmartphone />}>{m.closed_where_device()}</Place>
				<Place sign={<IconTerminal />}>{m.closed_where_admin()}</Place>
			</ul>
		</MessagePage>
	);
}

const Place = ({
	sign,
	children,
}: {
	sign: ReactNode;
	children: ReactNode;
}) => (
	<li className="grid grid-cols-[auto_minmax(0,1fr)] gap-3 [&>svg]:mt-0.5 [&>svg]:size-4 [&>svg]:text-ink-quiet">
		{sign}
		<span className="[overflow-wrap:anywhere]">{children}</span>
	</li>
);
