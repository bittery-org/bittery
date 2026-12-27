import { isConnectionRequired } from "@bittery/client-runtime/presentation";
import type { TeamPageData } from "@bittery/client-runtime/protocol";
import { useI18n } from "@bittery/i18n/react";
import {
	Avatar,
	Button,
	CardList,
	EmptyPlace,
	LoadingRows,
	Paper,
	Row,
	type RowCard,
} from "@bittery/ui";
import { IconChevronDown, IconUserPlus } from "@bittery/ui/icons";
import { useMemo, useState } from "react";
import { useFrame } from "../frame/frame-context";
import { useLeaveCard } from "../frame/leaving";
import { useOpenCard } from "../frame/open-card";
import { useItems } from "../items/items-provider";
import { AsideTitle } from "../pages/aside-page";
import { ServerProblem } from "../pages/server-problem";
import { FormerMemberNotices } from "./former-member-notice";
import { LeaveQuestion, RemoveQuestion } from "./leaving-the-team";
import { LockedAccounts } from "./locked-accounts";
import { NewcomerNotice } from "./newcomers";
import { OpenInvitations } from "./open-invitations";
import { PersonCard } from "./person-card";
import { sharedVaults, teamRoleName } from "./person-words";
import { TeamRow } from "./team-row";
import { canManageTeam, type TeamPerson, useTeam } from "./use-team";

/** With more people somebody looks for a name. */
const MANY = 8;

/** Everybody in the Team, and whoever is invited. */
export function TeamPage() {
	const { m } = useI18n();
	const { data, error, refetch } = useTeam({ isAskedAgain: true });
	if (data) return <Team {...data} />;
	return (
		<>
			<AsideTitle title={m.nav_item_team()} />
			{error ? (
				<ServerProblem
					isOffline={isConnectionRequired(error)}
					onRetry={() => void refetch()}
				/>
			) : (
				<LoadingRows label={m.team_loading()} />
			)}
		</>
	);
}

function Team({
	team,
	members,
	invitations,
	lockedAccounts,
	user,
}: TeamPageData) {
	const { m } = useI18n();
	const { focusSearch, invite } = useFrame();
	const {
		openId,
		open: openAtOnce,
		close: closeAtOnce,
	} = useOpenCard("person");
	const leaveCard = useLeaveCard();
	const open = (id: string) => leaveCard(() => openAtOnce(id));
	const close = () => leaveCard(closeAtOnce);
	const canManage = canManageTeam(team);
	const people = useMemo(() => {
		const isMe = ({ userId }: TeamPerson) => Number(userId === user.id);
		return [...members].sort(
			(a, b) =>
				isMe(b) - isMe(a) ||
				(members.length > MANY
					? a.name.localeCompare(b.name)
					: Date.parse(a.joinedAt) - Date.parse(b.joinedAt)),
		);
	}, [members, user.id]);
	const [leaving, setLeaving] = useState<TeamPerson | null>(null);
	const isAlone = members.length + invitations.length < 2;
	const inviteButton = (look: "main" | "normal") =>
		canManage &&
		invite && (
			<Button
				variant={look}
				size={look === "main" ? "big" : "normal"}
				onClick={invite}
				data-testid="invite-button"
			>
				<IconUserPlus />
				{m.invite_person()}
			</Button>
		);
	return (
		<CardList
			openId={openId}
			onClose={close}
			onLeaveTop={focusSearch}
			className="relative"
		>
			<AsideTitle title={m.nav_item_team()}>
				{!isAlone && inviteButton("normal")}
			</AsideTitle>
			{people
				.filter(({ waitingVaults }) => waitingVaults.length > 0)
				.map((person) => (
					<NewcomerNotice key={person.userId} person={person} />
				))}
			<FormerMemberNotices />
			<Paper aria-label={m.nav_item_team()}>
				{people.map((person) => (
					<PersonRow
						key={person.userId}
						person={person}
						isMe={person.userId === user.id}
						onOpen={() => open(person.userId)}
						card={
							person.userId === openId
								? {
										under: person.email,
										content: (
											<PersonCard
												person={person}
												teamId={team?.id ?? ""}
												isMe={person.userId === user.id}
												canManage={canManage}
												onRemove={
													canManage &&
													person.userId !== user.id &&
													person.role !== "owner"
														? () => setLeaving(person)
														: undefined
												}
												onLeave={
													person.userId === user.id && person.role !== "owner"
														? () => setLeaving(person)
														: undefined
												}
											/>
										),
										onClose: close,
										testId: "person-card",
									}
								: null
						}
					/>
				))}
			</Paper>
			{isAlone && invite && (
				<EmptyPlace
					title={m.team_alone()}
					hasPeople
					actions={inviteButton("main")}
				>
					{m.team_alone_text()}
				</EmptyPlace>
			)}
			{team && canManage && (
				<>
					<OpenInvitations teamId={team.id} invitations={invitations} />
					<TeamRow
						team={team}
						isOpen={openId === "team"}
						onOpen={() => open("team")}
						onClose={close}
						onSaved={closeAtOnce}
					/>
					<LockedAccounts teamId={team.id} accounts={lockedAccounts} />
				</>
			)}
			{team && (
				<>
					<RemoveQuestion
						teamId={team.id}
						person={leaving?.userId === user.id ? null : leaving}
						onClose={() => setLeaving(null)}
						onRemoved={closeAtOnce}
					/>
					<LeaveQuestion
						team={team}
						isOpen={leaving?.userId === user.id}
						onClose={() => setLeaving(null)}
					/>
				</>
			)}
		</CardList>
	);
}

function PersonRow({
	person,
	isMe,
	onOpen,
	card,
}: {
	person: TeamPerson;
	isMe: boolean;
	onOpen: () => void;
	card: RowCard | null;
}) {
	const { m } = useI18n();
	const { sortedVaults } = useItems();
	const { name, email, role, waitingVaults } = person;
	const count = sharedVaults(sortedVaults, person.userId).length;
	const waiting = waitingVaults.length;
	const vaultWord =
		count > 1
			? m.person_vaults({ count })
			: count === 1
				? m.person_one_vault()
				: waiting > 1
					? m.person_vaults_wait({ count: waiting })
					: waiting === 1
						? m.person_one_vault_waits()
						: m.person_no_vaults();
	return (
		<Row
			id={person.userId}
			testId="person-row"
			picture={<Avatar name={name} />}
			title={
				isMe ? (
					<>
						{name}{" "}
						<span className="font-normal text-ink-quiet">{m.members_me()}</span>
					</>
				) : (
					name
				)
			}
			titleText={name}
			marks={
				role !== "member" && (
					<span className="font-quiet text-ink-quiet text-small">
						{teamRoleName[role](m)}
					</span>
				)
			}
			detail={email}
			actions={
				<span className="pointer-events-none flex min-w-33 items-center justify-end gap-2 text-ink-quiet text-small phone:col-start-3 phone:min-w-0 phone:row-start-1 phone:mt-2.5 phone:gap-1 phone:self-start">
					{vaultWord}
					<IconChevronDown className="size-3.5" />
				</span>
			}
			onOpen={onOpen}
			card={card}
			className="phone:[&_[data-returns]]:col-end-[-1]"
		/>
	);
}
