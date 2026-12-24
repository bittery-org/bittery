import { useI18n } from "@bittery/i18n/react";
import { Button, Notice } from "@bittery/ui";
import { IconUserPlus } from "@bittery/ui/icons";
import { Link } from "@tanstack/react-router";
import { useGiveAccess } from "../vaults/give-access";
import { firstNameOf, peopleWord } from "../vaults/people";
import { useHiddenWishes } from "../vaults/remembered-here";
import { vaultRoleName } from "../vaults/role-menu";
import { VaultSign } from "../vaults/vault-look";
import { Unfolding } from "./foldable";
import { PersonWords } from "./key-words";
import { type TeamPerson, useTeam } from "./use-team";
import { useVaultsToGive } from "./wished-vaults";

/** Whoever has joined and waits for Vaults that this person may give. */
export function useNewcomers(): readonly TeamPerson[] {
	const canGive = useVaultsToGive().length > 0;
	const members = useTeam(canGive).data?.members ?? [];
	return members.filter(({ waitingVaults }) => waitingVaults.length > 0);
}

/** On the first page. There it can be hidden, and it stays under Team. */
export function NewcomersToday() {
	const { m } = useI18n();
	const { isHidden, hide } = useHiddenWishes();
	const people = useNewcomers()
		.map((person) => ({
			person,
			wishes: person.waitingVaults.map(
				({ vaultId }) => `${person.userId}/${vaultId}`,
			),
		}))
		.filter(({ wishes }) => !wishes.every(isHidden));
	const [first, ...more] = people;
	if (!first) return null;
	const onHide = () => hide(people.flatMap(({ wishes }) => wishes));
	if (more.length === 0)
		return <NewcomerNotice person={first.person} onHide={onHide} />;
	return (
		<Notice
			data-testid="newcomers"
			sign={<IconUserPlus />}
			title={m.newcomers_wait({
				people: peopleWord(
					people.map(({ person }) => firstNameOf(person.name)),
					3,
				),
			})}
			className="mt-1"
			onHide={onHide}
			action={
				<Button variant="main" render={<Link to="/team" />}>
					{m.newcomers_look()}
				</Button>
			}
		/>
	);
}

/** "Karla is here": who it is, what they wait for, and one button that gives them all of it. */
export function NewcomerNotice({
	person,
	onHide,
}: {
	person: TeamPerson;
	onHide?: () => void;
}) {
	const { m } = useI18n();
	const { give, isGiving } = useGiveAccess();
	const vaults = useVaultsToGive();
	const { waitingVaults } = person;
	const name = firstNameOf(person.name);
	const [only] = waitingVaults.length === 1 ? waitingVaults : [];
	return (
		<Notice
			data-testid="newcomer"
			data-member-email={person.email}
			sign={<IconUserPlus />}
			title={
				only
					? m.newcomer_one({ name, vault: only.name })
					: m.newcomer({ name, count: waitingVaults.length })
			}
			className="mt-1"
			isTall
			onHide={onHide}
			action={
				<Button
					variant="main"
					onClick={() => void give({ people: [person], vaults: waitingVaults })}
					busy={isGiving(person.userId) && m.access_giving()}
				>
					{m.access_give()}
				</Button>
			}
		>
			<p>{person.email}</p>
			<ul className="mt-1.5 flex flex-wrap gap-x-4 gap-y-1">
				{waitingVaults.map(({ vaultId, name, role }) => {
					const vault = vaults.find(({ id }) => id === vaultId);
					return (
						<li key={vaultId} className="flex items-center gap-1.5">
							{vault && <VaultSign vault={vault} />}
							<span className="text-ink">{name}</span>
							<span className="text-ink-quiet">{vaultRoleName[role](m)}</span>
						</li>
					);
				})}
			</ul>
			<Unfolding
				summary={m.key_words_of({ name })}
				className="mt-1.5 inline-flex text-ink-quiet phone:h-9"
			>
				<PersonWords userId={person.userId} name={name} />
			</Unfolding>
		</Notice>
	);
}
