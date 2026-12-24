import { useI18n } from "@bittery/i18n/react";
import {
	Button,
	Dialog,
	DialogContent,
	DialogFooter,
	DialogHeader,
	DialogTitle,
	Field,
	FieldGroup,
	Input,
	Segmented,
} from "@bittery/ui";
import { useState } from "react";
import { isEmail } from "../outside/email";
import { usePlatform } from "../platform";
import { LinkToCopy } from "../sharing/link-to-copy";
import { type Invited, type InvitedRole, useInvite } from "./use-invite";
import { useTeam } from "./use-team";

/** Invites one person into the Team. Bittery makes the link, and the person who invites sends it. */
export function InviteDialog({
	isOpen,
	onChange,
}: {
	isOpen: boolean;
	onChange: (isOpen: boolean) => void;
}) {
	const { m } = useI18n();
	return (
		<Dialog open={isOpen} onOpenChange={onChange}>
			<DialogContent
				className="[--form-label:6.25rem]"
				initialFocus={() => document.getElementById("invite-email")}
				data-testid="invite-dialog"
			>
				<DialogHeader>
					<DialogTitle>{m.invite_person()}</DialogTitle>
				</DialogHeader>
				<Invite onDone={() => onChange(false)} />
			</DialogContent>
		</Dialog>
	);
}

/** The link of an Invitation that is there already. */
export function InvitationLinkDialog({
	link,
	onClose,
}: {
	link: { token: string; email: string } | null;
	onClose: () => void;
}) {
	const { m } = useI18n();
	return (
		<Dialog open={link !== null} onOpenChange={(open) => !open && onClose()}>
			<DialogContent>
				<DialogHeader>
					<DialogTitle>{m.invite_link()}</DialogTitle>
				</DialogHeader>
				{link && (
					<InvitationLink {...link} isWithoutVaults={false} onDone={onClose} />
				)}
			</DialogContent>
		</Dialog>
	);
}

function Invite({ onDone }: { onDone: () => void }) {
	const [sent, setSent] = useState<(Invited & { email: string }) | null>(null);
	return sent ? (
		<InvitationLink {...sent} onDone={onDone} />
	) : (
		<InviteForm onDone={onDone} onSent={setSent} />
	);
}

function InviteForm({
	onDone,
	onSent,
}: {
	onDone: () => void;
	onSent: (sent: Invited & { email: string }) => void;
}) {
	const { m } = useI18n();
	const team = useTeam().data?.team;
	const { invite, isSending } = useInvite();
	const [email, setEmail] = useState("");
	const [role, setRole] = useState<InvitedRole>("member");
	const [problem, setProblem] = useState<string>();
	const send = async () => {
		// An Account keeps its address in lower case, and an Invitation has to match it.
		const address = email.trim().toLowerCase();
		if (!isEmail(address)) {
			setProblem(m.sign_in_email_invalid());
			document.getElementById("invite-email")?.focus();
			return;
		}
		if (!team || isSending) return;
		const invited = await invite({ teamId: team.id, email: address, role });
		if (invited) onSent({ ...invited, email: address });
	};
	return (
		<form
			noValidate
			onSubmit={(event) => {
				event.preventDefault();
				void send();
			}}
			className="grid gap-2 phone:flex phone:flex-1 phone:flex-col phone:gap-2.5"
		>
			<Field label={m.sign_in_email()} error={problem}>
				<Input
					id="invite-email"
					type="email"
					autoCapitalize="off"
					value={email}
					onValueChange={(next) => {
						setProblem(undefined);
						setEmail(next);
					}}
				/>
			</Field>
			<FieldGroup
				label={m.invite_role()}
				hint={role === "admin" && m.invite_role_admin()}
			>
				<Segmented
					label={m.invite_role()}
					value={role}
					onChange={setRole}
					options={[
						{ value: "member", label: m.team_role_member() },
						{ value: "admin", label: m.team_role_admin() },
					]}
				/>
			</FieldGroup>
			<DialogFooter className="mt-1 phone:mt-auto">
				<Button onClick={onDone} className="phone:hidden">
					{m.cancel()}
				</Button>
				<Button
					type="submit"
					variant="main"
					busy={isSending && m.invite_sending()}
					data-testid="invite-submit-button"
				>
					{m.invite_make()}
				</Button>
			</DialogFooter>
		</form>
	);
}

function InvitationLink({
	token,
	email,
	isWithoutVaults,
	onDone,
}: Invited & { email: string; onDone: () => void }) {
	const { m } = useI18n();
	const { invitationUrl } = usePlatform();
	return (
		<div className="grid gap-2 phone:flex phone:flex-1 phone:flex-col phone:gap-2.5">
			<p className="mb-1 text-pretty text-ink-soft">
				{m.invite_send_link({ email })}{" "}
				{isWithoutVaults ? m.invite_without_vaults() : m.invite_vaults_later()}
			</p>
			<LinkToCopy
				url={invitationUrl(token)}
				place="invitation"
				name={m.invite_link()}
				testId="invite"
			/>
			<DialogFooter className="mt-1 phone:mt-auto">
				<Button onClick={onDone}>{m.done()}</Button>
			</DialogFooter>
		</div>
	);
}
