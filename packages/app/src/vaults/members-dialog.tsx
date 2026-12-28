import {
	errorText,
	isCancelled,
	type RuntimeVaultOption,
} from "@bittery/client-runtime/presentation";
import type { VaultRole } from "@bittery/client-runtime/protocol";
import { useRuntimeClient } from "@bittery/client-runtime/react";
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
	Notice,
	Segmented,
} from "@bittery/ui";
import { IconUserPlus } from "@bittery/ui/icons";
import { useState } from "react";
import { useToast } from "../frame/messages";
import { FormerMemberNotices } from "../team/former-member-notice";
import { byName, useTeam } from "../team/use-team";
import { useGiveAccess } from "./give-access";
import { MemberRole, RemoveFromVault, type VaultMember } from "./member-role";
import { peopleWord, strangersIn } from "./people";
import { ROLES, vaultRoleName } from "./role-menu";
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
	const team = useTeam({ isAskedAgain: true });
	const others = (team.data?.members ?? []).filter(
		({ userId }) => !vault.members.some((member) => member.userId === userId),
	);
	const waiting = others.flatMap((person) => {
		const wish = person.waitingVaults.find(
			({ vaultId }) => vaultId === vault.id,
		);
		return wish ? [{ person, wish }] : [];
	});
	const missing = others
		.filter((person) => !waiting.some((each) => each.person === person))
		.sort(byName);
	const { give, isGiving } = useGiveAccess();
	const add = (people: typeof missing, role: VaultRole = "member") =>
		give({
			people,
			vaults: [{ vaultId: vault.id, name: vault.name, role }],
		});
	const [newRole, setNewRole] = useState<VaultRole>("member");
	const client = useRuntimeClient();
	const toast = useToast();
	const strangers = strangersIn(vault);
	const confirmStrangers = async () => {
		try {
			await client.confirmVaultMembers({
				accountId: vault.accountId,
				vaultId: vault.id,
				userIds: strangers.map(({ userId }) => userId),
			});
		} catch (error) {
			if (!isCancelled(error)) toast.error(errorText(error));
		}
	};
	const hasMany = missing.length > MANY;
	const [leaving, setLeaving] = useState<VaultMember | null>(null);
	const [isAsking, setIsAsking] = useState(false);
	return (
		<>
			{strangers.length > 0 && (
				<Notice
					role="alert"
					sign={<IconUserPlus />}
					title={m.members_strangers({
						people: peopleWord(strangers.map(({ name }) => name)),
					})}
					className="mt-1"
					action={
						<Button onClick={() => void confirmStrangers()}>
							{m.members_strangers_right()}
						</Button>
					}
				>
					{m.members_strangers_text()}
				</Notice>
			)}
			{canManage && <FormerMemberNotices vaultId={vault.id} />}
			{canManage && hasMany && (
				<div className="pt-1 pb-2">
					<ManyChooser
						title={m.members_who_sees({ vault: vault.name })}
						ask={m.members_find()}
						options={missing.map(({ userId, name, email }) => ({
							value: userId,
							label: name,
							detail: email,
							sign: <Avatar name={name} className="size-6 text-[0.5625rem]" />,
						}))}
						values={[]}
						onApply={(userIds) =>
							void add(
								missing.filter(({ userId }) => userIds.includes(userId)),
								newRole,
							)
						}
						extra={
							<Segmented
								label={m.members_new_role()}
								value={newRole}
								onChange={setNewRole}
								options={ROLES.map((value) => ({
									value,
									label: vaultRoleName[value](m),
								}))}
								className="flex *:flex-1"
							/>
						}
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
							) : strangers.includes(member) ? (
								<>
									{member.name}{" "}
									<span className="font-medium text-symbol text-small">
										{m.members_stranger()}
									</span>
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
				{canManage &&
					waiting.map(({ person, wish }) => (
						<Line
							key={person.userId}
							data-testid="waiting-member"
							data-member-email={person.email}
							picture={<Avatar name={person.name} />}
							title={person.name}
							detail={person.email}
							end={
								<>
									<span className="text-ink-quiet text-small">
										{m.person_vault_waits()}
									</span>
									<Button
										onClick={() =>
											void give({ people: [person], vaults: [wish] })
										}
										busy={isGiving(person.userId) && m.access_giving()}
									>
										{m.access_give()}
									</Button>
								</>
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
										onClick={() => void add([person])}
										busy={isGiving(person.userId) && m.members_adding()}
									>
										{m.members_add()}
									</Button>
								}
							/>
						))}
					</Lines>
				</>
			)}
			{canManage && team.isError && (
				<p role="status" className="mt-3 text-pretty text-ink-quiet text-small">
					{m.members_missing_unknown()}
				</p>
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
