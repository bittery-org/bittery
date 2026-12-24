import { useI18n } from "@bittery/i18n/react";
import { Button, Field, Input } from "@bittery/ui";
import { IconMail } from "@bittery/ui/icons";
import { useState } from "react";
import { CodeInput } from "../outside/code-input";
import { isEmail } from "../outside/email";
import { OutsideForm, QuietLinks, quietLink } from "../outside/outside-page";
import { OpensOnce } from "./closed-link";
import { SheetMessage, SheetSmallPrint } from "./shared-link-page";

/**
 * A link for one address. The first step only has a code sent. The code is what opens the link, so
 * nothing is used up before.
 */
export function LinkForOne({
	from,
	opensOnce,
	onSendCode,
	onOpen,
}: {
	/** Who sent it, if they say so. */
	from: string | null;
	opensOnce: boolean;
	/** Both answer what went wrong, or nothing. */
	onSendCode: (email: string) => Promise<string | null>;
	onOpen: (email: string, code: string) => Promise<string | null>;
}) {
	const { m } = useI18n();
	const [email, setEmail] = useState("");
	const [code, setCode] = useState("");
	const [hasCode, setHasCode] = useState(false);
	const [error, setError] = useState<string | null>(null);
	const [isBusy, setIsBusy] = useState(false);
	const run = async (work: () => Promise<string | null>) => {
		setIsBusy(true);
		const problem = await work();
		setIsBusy(false);
		setError(problem);
		return problem === null;
	};
	const address = email.trim().toLowerCase();

	const sendCode = async () => {
		if (!isEmail(address)) return setError(m.sign_in_email_invalid());
		if (await run(() => onSendCode(address))) setHasCode(true);
	};

	if (!hasCode)
		return (
			<SheetMessage
				key="address"
				sign={<IconMail />}
				from={from}
				title={m.share_page_only_you()}
				text={
					from
						? m.share_page_only_you_text_by({ name: from })
						: m.share_page_only_you_text()
				}
				hasField
			>
				<div className="w-full text-left">
					<OutsideForm onSubmit={() => void sendCode()}>
						<Field label={m.sign_in_email()} error={error} isTall>
							<Input
								id="email"
								type="email"
								autoComplete="email"
								autoCapitalize="off"
								autoFocus
								value={email}
								onValueChange={(next) => {
									setError(null);
									setEmail(next);
								}}
							/>
						</Field>
						<Button
							type="submit"
							variant="main"
							size="wide"
							busy={isBusy && m.recover_email_busy()}
						>
							{m.recover_email_action()}
						</Button>
					</OutsideForm>
				</div>
				<SheetSmallPrint>{m.share_page_no_account()}</SheetSmallPrint>
			</SheetMessage>
		);
	return (
		<SheetMessage
			key="code"
			sign={<IconMail />}
			from={from}
			title={m.recover_code_title()}
			text={m.recover_code_text({ email: address })}
			hasField
		>
			<div className="w-full text-left">
				<OutsideForm
					onSubmit={() => {
						if (code.length === 6) void run(() => onOpen(address, code));
					}}
				>
					<CodeInput
						value={code}
						error={error ?? undefined}
						onChange={(next) => {
							setError(null);
							setCode(next);
						}}
					/>
					{opensOnce && <OpensOnce className="my-1" />}
					<Button
						type="submit"
						variant="main"
						size="wide"
						disabled={code.length !== 6}
						busy={isBusy && m.share_page_see_busy()}
					>
						{m.share_page_code_action()}
					</Button>
				</OutsideForm>
				<QuietLinks>
					<button
						type="button"
						disabled={isBusy}
						onClick={() => void run(() => onSendCode(address))}
						className={quietLink}
					>
						{m.recover_code_again()}
					</button>
					<button
						type="button"
						onClick={() => {
							setHasCode(false);
							setCode("");
							setError(null);
						}}
						className={quietLink}
					>
						{m.share_page_code_other()}
					</button>
				</QuietLinks>
			</div>
		</SheetMessage>
	);
}
