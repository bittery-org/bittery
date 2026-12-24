import {
	errorText,
	isCancelled,
	type RuntimeVaultOption,
} from "@bittery/client-runtime/presentation";
import {
	useRuntimeRemoveVaultMember,
	useRuntimeUpdateVaultMemberRole,
} from "@bittery/client-runtime/react";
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
	Menu,
	MenuChoice,
	MenuContent,
	MenuItem,
	MenuSeparator,
	MenuTrigger,
	Question,
	QuestionPoints,
	toast,
} from "@bittery/ui";
import {
	IconChevronDown,
	IconEye,
	IconLogOut,
	IconUserPlus,
} from "@bittery/ui/icons";
import { type ReactNode, useState } from "react";
import { useItems } from "../items/items-provider";
import { firstNameOf } from "./people";
import {
	useAddMembers,
	useMissingMembers,
	VAULT_MEMBER_KEYS,
} from "./use-vault-members";
import { VaultSign } from "./vault-look";

type Member = RuntimeVaultOption["members"][number];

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
	const [leaving, setLeaving] = useState<Member | null>(null);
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
				<RemoveQuestion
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

export const roleName = {
	owner: (m) => m.vaults_common_role_owner(),
	admin: (m) => m.vaults_common_role_admin(),
	member: (m) => m.vaults_common_role_member(),
	"read-only": (m) => m.vaults_common_role_read_only(),
} satisfies Record<
	Member["role"],
	(m: ReturnType<typeof useI18n>["m"]) => string
>;

const ROLES = ["admin", "member", "read-only"] as const;

/** What somebody may do in the Vault. Nobody changes the owner, and admins do not change each other. */
function MemberRole({
	vault,
	member,
	onRemove,
}: {
	vault: RuntimeVaultOption;
	member: Member;
	onRemove: () => void;
}): ReactNode {
	const { m } = useI18n();
	const updateRole = useRuntimeUpdateVaultMemberRole(VAULT_MEMBER_KEYS);
	const role = roleName[member.role](m);
	const canChange =
		!member.isYou &&
		member.role !== "owner" &&
		(vault.role === "owner" ||
			(vault.role === "admin" && member.role !== "admin"));
	if (!canChange)
		return <span className="text-ink-quiet text-small">{role}</span>;
	const name = firstNameOf(member.name);
	return (
		<Menu>
			<MenuTrigger
				render={
					<Button
						variant="quiet"
						className="-mr-3"
						busy={updateRole.isPending && m.members_role_changing()}
						aria-label={m.members_role_of({ name, role })}
						data-testid="member-role"
					/>
				}
			>
				{role}
				<IconChevronDown className="size-3.5" />
			</MenuTrigger>
			<MenuContent>
				<MenuChoice
					value={member.role}
					onChange={(next) =>
						updateRole.mutate(
							{ vaultId: vault.id, userId: member.userId, role: next },
							{ onError: (error) => toast.error(errorText(error)) },
						)
					}
					options={ROLES.map((value) => ({
						value,
						label: roleName[value](m),
					}))}
				/>
				<MenuSeparator />
				<MenuItem isDangerous onClick={onRemove} data-testid="member-remove">
					{m.members_remove_from({ vault: vault.name })}
				</MenuItem>
			</MenuContent>
		</Menu>
	);
}

function RemoveQuestion({
	vault,
	member,
	isOpen,
	onChange,
}: {
	vault: RuntimeVaultOption;
	member: Member;
	isOpen: boolean;
	onChange: (isOpen: boolean) => void;
}) {
	const { m } = useI18n();
	const { items } = useItems();
	const name = firstNameOf(member.name);
	const removal = useRuntimeRemoveVaultMember(VAULT_MEMBER_KEYS);
	const passwords = items.filter(
		({ vaultId, password }) => vaultId === vault.id && password,
	).length;
	const remove = async () => {
		try {
			const { vaultIdsDue, vaultsDueForOthers } = await removal.mutateAsync({
				vaultId: vault.id,
				userId: member.userId,
			});
			onChange(false);
			toast(m.members_removed({ name, vault: vault.name }), {
				description:
					vaultIdsDue.length + vaultsDueForOthers > 0
						? m.members_key_due()
						: undefined,
			});
		} catch (error) {
			if (!isCancelled(error)) toast.error(errorText(error));
		}
	};
	return (
		<Question
			open={isOpen}
			onOpenChange={onChange}
			title={m.members_remove_title({ name, vault: vault.name })}
			cancelLabel={m.cancel()}
			confirmLabel={m.members_remove({ name })}
			isDangerous
			staysOpen
			busy={removal.isPending && m.members_removing()}
			testId="remove-member-question"
			onConfirm={() => void remove()}
		>
			<QuestionPoints
				points={[
					{
						sign: <IconLogOut />,
						title: m.members_remove_at_once(),
						text: m.members_remove_at_once_text({ name }),
					},
					...(passwords > 0
						? [
								{
									sign: <IconEye />,
									title:
										passwords === 1
											? m.members_could_see_one({ name })
											: m.members_could_see({ name, count: passwords }),
									text: m.members_could_see_text(),
								},
							]
						: []),
				]}
			/>
		</Question>
	);
}
