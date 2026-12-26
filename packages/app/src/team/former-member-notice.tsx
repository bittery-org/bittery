import type { RuntimeFormerMember } from "@bittery/client-runtime/presentation";
import { errorText, isCancelled } from "@bittery/client-runtime/presentation";
import { useRuntimeClient } from "@bittery/client-runtime/react";
import { useI18n } from "@bittery/i18n/react";
import { Button, Notice, Question } from "@bittery/ui";
import { IconEye } from "@bittery/ui/icons";
import { Link } from "@tanstack/react-router";
import { useState } from "react";
import { useToast } from "../frame/messages";
import { useItems } from "../items/items-provider";
import { firstNameOf } from "../vaults/people";
import { countOf } from "./former-member";

/** "Oskar could see 28 passwords": for everybody who left, or only for those who left this Vault. */
export function FormerMemberNotices({ vaultId }: { vaultId?: string }) {
	const { formerMembers } = useItems();
	return formerMembers
		.filter(
			({ passwords, vaults }) =>
				passwords.length > 0 &&
				(!vaultId || vaults.some((vault) => vault.vaultId === vaultId)),
		)
		.map((person) => (
			<FormerMemberNotice key={person.userId} person={person} />
		));
}

function FormerMemberNotice({ person }: { person: RuntimeFormerMember }) {
	const { m } = useI18n();
	const [isAsking, setIsAsking] = useState(false);
	const { handled, passwords } = person;
	return (
		<>
			<Notice
				data-testid="former-member"
				sign={<IconEye />}
				title={useCouldSee(person)}
				className="mt-1"
				onHide={() => setIsAsking(true)}
				action={
					<Button
						render={
							<Link
								to="/team/former/$userId"
								params={{ userId: person.userId }}
							/>
						}
					>
						{m.former_look()}
					</Button>
				}
			>
				{handled > 0
					? m.former_some_done({ done: handled, left: passwords.length })
					: m.former_change_these()}
			</Notice>
			<HideQuestion person={person} isOpen={isAsking} onChange={setIsAsking} />
		</>
	);
}

/** With the Vault, if it was only one. */
export function useCouldSee(person: RuntimeFormerMember): string {
	const { m } = useI18n();
	const { vaultById } = useItems();
	const name = firstNameOf(person.name);
	const count = countOf(person);
	const [only] = person.vaults.length === 1 ? person.vaults : [];
	const vault = only && vaultById.get(only.vaultId)?.name;
	if (vault)
		return count === 1
			? m.former_could_see_one_in({ name, vault })
			: m.former_could_see_in({ name, count, vault });
	return count === 1
		? m.members_could_see_one({ name })
		: m.members_could_see({ name, count });
}

/** It goes for everybody who manages the Vaults, and nobody can bring it back. */
function HideQuestion({
	person,
	isOpen,
	onChange,
}: {
	person: RuntimeFormerMember;
	isOpen: boolean;
	onChange: (isOpen: boolean) => void;
}) {
	const { m } = useI18n();
	const toast = useToast();
	const runtime = useRuntimeClient();
	const { accountId } = useItems();
	const [isHiding, setIsHiding] = useState(false);
	const hide = async () => {
		if (!accountId) return;
		setIsHiding(true);
		try {
			await runtime.hideFormerMember({ accountId, userId: person.userId });
			onChange(false);
		} catch (error) {
			if (!isCancelled(error)) toast.error(errorText(error));
		} finally {
			setIsHiding(false);
		}
	};
	return (
		<Question
			open={isOpen}
			onOpenChange={onChange}
			title={m.former_hide_question()}
			description={m.former_hide_text({ name: firstNameOf(person.name) })}
			cancelLabel={m.cancel()}
			confirmLabel={m.former_hide()}
			isDangerous
			staysOpen
			busy={isHiding && m.former_hiding()}
			testId="hide-former-member"
			onConfirm={() => void hide()}
		/>
	);
}
