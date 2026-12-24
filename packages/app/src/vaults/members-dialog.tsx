import type { RuntimeVaultOption } from "@bittery/client-runtime/presentation";
import { useI18n } from "@bittery/i18n/react";
import {
	Avatar,
	Button,
	DialogContent,
	DialogFooter,
	DialogHeader,
	DialogTitle,
	Line,
	Lines,
	ManyChooser,
} from "@bittery/ui";
import { IconUserPlus } from "@bittery/ui/icons";
import { useState } from "react";
import { MemberRole, RemoveFromVault, type VaultMember } from "./member-role";
import { useAddMembers, useMissingMembers } from "./use-vault-members";
import { VaultSign } from "./vault-look";

/** From here on people are chosen from a list with a search instead of standing here one by one. */
const MANY = 8;

interface MembersProps {
	vault: RuntimeVaultOption;
	/** Lets others into a Vault that is only for one person. */
	onShare?: () => void;
}

/** Who sees a Vault, and what each of them may do. */
export function MembersDialog({
	onClose,
	...props
}: MembersProps & { onClose: () => void }) {
	const { m } = useI18n();
	return (
		<DialogContent
			className="w-[min(32rem,100%-2rem)]"
			data-testid="members-dialog"
		>
			<DialogHeader>
				<div className="flex items-center gap-3 phone:h-15">
					<VaultSign vault={props.vault} look="tile" className="-my-1 size-8" />
					<DialogTitle className="min-w-0 truncate">
						{m.members_of({ vault: props.vault.name })}
					</DialogTitle>
				</div>
			</DialogHeader>
			<div className="phone:flex-1">
				<Members {...props} />
			</div>
			<DialogFooter className="phone:mt-auto">
				<Button onClick={onClose}>{m.done()}</Button>
			</DialogFooter>
		</DialogContent>
	);
}

function Members({ vault, onShare }: MembersProps) {
	const { m } = useI18n();
	const canManage =
		vault.type === "team" && (vault.role === "owner" || vault.role === "admin");
	const team = useMissingMembers(vault, canManage).data ?? [];
	const missing = team.filter(
		({ userId }) => !vault.members.some((member) => member.userId === userId),
	);
	const { add, isAdding } = useAddMembers();
	const hasMany = missing.length > MANY;
	const [leaving, setLeaving] = useState<VaultMember | null>(null);
	const [isAsking, setIsAsking] = useState(false);
	return (
		<>
			{hasMany && (
				<div className="pt-1 pb-2">
					<ManyChooser
						title={m.members_who_sees({ vault: vault.name })}
						ask={m.members_find()}
						options={missing.map(({ userId, name }) => ({
							value: userId,
							label: name,
							sign: <Avatar name={name} className="size-6 text-[0.5625rem]" />,
						}))}
						values={[]}
						onApply={(userIds) => void add(vault, userIds)}
						applyLabel={m.members_add()}
						trigger={
							<Button>
								<IconUserPlus />
								{m.members_add_people()}
							</Button>
						}
					/>
				</div>
			)}
			<Lines aria-label={m.members_of({ vault: vault.name })}>
				{vault.members.map((member) => (
					<Line
						key={member.userId}
						data-testid="member-row"
						data-member-id={member.userId}
						data-member-email={member.email}
						picture={<Avatar name={member.name} />}
						title={
							member.isYou ? (
								<>
									{member.name}{" "}
									<span className="text-ink-quiet">{m.members_me()}</span>
								</>
							) : (
								member.name
							)
						}
						detail={member.email}
						end={
							<MemberRole
								vault={vault}
								member={member}
								onRemove={() => {
									setLeaving(member);
									setIsAsking(true);
								}}
							/>
						}
					/>
				))}
			</Lines>
			{/* Not in the row, because that goes before the Server has answered. */}
			{leaving && (
				<RemoveFromVault
					vault={vault}
					member={leaving}
					isOpen={isAsking}
					onChange={setIsAsking}
				/>
			)}
			{canManage && !hasMany && missing.length > 0 && (
				<>
					<h3 className="mt-3 text-ink-quiet text-small">
						{m.members_missing()}
					</h3>
					<Lines aria-label={m.members_missing()}>
						{missing.map((person) => (
							<Line
								key={person.userId}
								data-testid="missing-member"
								data-member-email={person.email}
								picture={<Avatar name={person.name} />}
								title={person.name}
								detail={person.email}
								end={
									<Button
										onClick={() => void add(vault, [person.userId])}
										busy={isAdding(person.userId) && m.members_adding()}
									>
										{m.members_add()}
									</Button>
								}
							/>
						))}
					</Lines>
				</>
			)}
			{onShare && (
				<div className="mt-1 border-t pt-4">
					<p className="mb-3 text-pretty text-ink-soft">
						{m.members_only_you()}
					</p>
					<Button onClick={onShare} data-testid="share-vault-button">
						<IconUserPlus />
						{m.vault_share()}
					</Button>
				</div>
			)}
		</>
	);
}
