import type { AuditLogEvent } from "@bittery/client-runtime/protocol";
import { formatDate } from "@bittery/i18n/format/browser";
import { useI18n } from "@bittery/i18n/react";
import { Avatar, GroupWord, Paper, Row, RowGroup } from "@bittery/ui";
import { IconLink } from "@bittery/ui/icons";
import { useMemo } from "react";
import { useOpenCard } from "../frame/open-card";
import { useItems } from "../items/items-provider";
import { timeWord } from "../items/time-word";
import type { TeamPerson } from "../team/use-team";
import { firstNameOf } from "../vaults/people";
import { DeedCard } from "./deed-card";
import { eventWord, type KnownNames } from "./event-words";

/** What somebody did several times in a row stands there once. */
interface Deed {
	/** The last one first. */
	events: [AuditLogEvent, ...AuditLogEvent[]];
	who: string;
	/** Tells people with the same name apart. */
	address: string | null;
	what: string;
}

/** The Server counts these itself, and a number of a number says nothing. */
const HAS_NUMBER = new Set(["sign_in_failed", "recovery_code_failed"]);

/** The newest first, under the day or the month in which it happened. */
export function Events({
	events,
	people,
}: {
	events: readonly AuditLogEvent[];
	people: readonly TeamPerson[];
}) {
	const { m } = useI18n();
	const known = useKnownNames(people, events);
	const days = useMemo(() => {
		/** Everybody with this name, here and in the Team. */
		const namesakes = new Map<string, Set<string>>();
		for (const { userId, name } of [
			...people,
			...events.map(({ actor }) => actor),
		])
			if (name && userId)
				namesakes.set(name, (namesakes.get(name) ?? new Set()).add(userId));
		const byDay = new Map<string, Deed[]>();
		for (const event of events) {
			const day = timeWord(event.timestamp);
			const deeds = byDay.get(day) ?? [];
			if (deeds.length === 0) byDay.set(day, deeds);
			const { name, email } = event.actor;
			const who =
				name ||
				email ||
				(isFromOutside(event)
					? m.admin_somebody_with_link()
					: m.admin_somebody());
			const what = eventWord(event, known);
			const last = deeds.at(-1);
			const isAgain =
				last?.who === who &&
				last.events[0].actor.userId === event.actor.userId &&
				last.what === what;
			const isShared = name !== null && (namesakes.get(name)?.size ?? 0) > 1;
			if (last && isAgain && !HAS_NUMBER.has(event.action))
				last.events.push(event);
			else
				deeds.push({
					events: [event],
					who,
					address: isShared ? email : null,
					what,
				});
		}
		return [...byDay];
	}, [events, people, known, m]);
	return days.map(([day, deeds]) => (
		<RowGroup key={day} heading={<GroupWord>{day}</GroupWord>}>
			<Paper aria-label={day}>
				{deeds.map((deed) => (
					<DeedRow key={deed.events[0].id} deed={deed} />
				))}
			</Paper>
		</RowGroup>
	));
}

/** Somebody without an Account opened a shared link. */
const isFromOutside = ({ source }: AuditLogEvent) =>
	source === "share_access_log";

function DeedRow({ deed: { events, who, address, what } }: { deed: Deed }) {
	const { m } = useI18n();
	const { openId, open, close } = useOpenCard("event");
	const [latest] = events;
	const count = events.length;
	return (
		<Row
			id={latest.id}
			testId="event-row"
			picture={
				<Avatar
					name={who}
					sign={isFromOutside(latest) ? <IconLink /> : undefined}
				/>
			}
			title={
				address ? (
					<>
						{who} <span className="font-normal text-ink-quiet">{address}</span>
					</>
				) : (
					who
				)
			}
			titleText={latest.actor.email ?? undefined}
			columns="grid-cols-[var(--spacing-tile)_minmax(0,0.6fr)_minmax(0,1.6fr)_auto]"
			detail={
				<span
					className={
						latest.result === "failure" ? "text-danger-ink" : undefined
					}
				>
					{count > 1 ? m.admin_times({ what, count }) : what}
				</span>
			}
			actions={
				<time
					dateTime={latest.timestamp}
					className="pointer-events-none text-ink-quiet text-small tabular-nums phone:col-start-3 phone:row-start-1 phone:mt-2.5 phone:self-start"
				>
					{momentOf(latest.timestamp)}
				</time>
			}
			className="phone:[&_[data-returns]]:col-end-[-1]"
			onOpen={() => open(latest.id)}
			card={
				openId === latest.id
					? {
							under: what,
							content: <DeedCard events={events} />,
							onClose: close,
							testId: "event-card",
						}
					: null
			}
		/>
	);
}

function useKnownNames(
	people: readonly TeamPerson[],
	events: readonly AuditLogEvent[],
): KnownNames {
	const { items, trashedItems, vaultById } = useItems();
	return useMemo(() => {
		/** The first name is enough as long as nobody else has it, and then the whole one. */
		const names = new Map(
			people.map(({ userId, name, email }) => {
				const others = people.filter((other) => other.userId !== userId);
				const first = firstNameOf(name);
				const word = !others.some((other) => firstNameOf(other.name) === first)
					? first
					: !others.some((other) => other.name === name)
						? name
						: `${name} (${email})`;
				return [userId, word];
			}),
		);
		// Whoever has left is not in the Team, but the log names them wherever they did something.
		for (const { actor } of events)
			if (actor.userId && actor.name && !names.has(actor.userId))
				names.set(actor.userId, actor.name);
		const known = new Map(
			[...items, ...trashedItems].map((item) => [item.id, item]),
		);
		return {
			person: (userId) => names.get(userId),
			vault: (vaultId) => vaultById.get(vaultId)?.name,
			item: (itemId) => known.get(itemId),
		};
	}, [people, events, items, trashedItems, vaultById]);
}

/** The heading says the day of what is new. What is older needs its date. */
function momentOf(timestamp: string, now = new Date()): string {
	const date = new Date(timestamp);
	const isRecent = now.getTime() - date.getTime() < 36 * 3_600_000;
	return formatDate(date, {
		...(!isRecent && { day: "numeric", month: "short" }),
		hour: "2-digit",
		minute: "2-digit",
	});
}
