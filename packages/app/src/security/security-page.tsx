import { useI18n } from "@bittery/i18n/react";
import {
	CardList,
	LoadingRows,
	LongPaper,
	PaperHeading,
	QuietPlace,
	Row,
	type RowCard,
} from "@bittery/ui";
import {
	IconChevronDown,
	IconLaptop,
	IconShield,
	IconShieldCheck,
	IconTriangleAlert,
} from "@bittery/ui/icons";
import { Link } from "@tanstack/react-router";
import { type ComponentProps, useEffect, useRef } from "react";
import { useFrame } from "../frame/frame-context";
import { useToast } from "../frame/messages";
import { useMadePasswords } from "../items/entry/made-passwords";
import { ItemUnder } from "../items/item-card";
import { ItemTile } from "../items/item-tile";
import { type Item, useItems } from "../items/items-provider";
import { useOpenItem } from "../items/open-item";
import { AsideLead, AsideTitle } from "../pages/aside-page";
import { ChangePassword } from "./change-password";
import { LeakQuestion, LeakState, useLeakCheck } from "./leak-check";
import type { PasswordGroup, PasswordReport } from "./password-report";
import { usePasswordReport } from "./password-reports";
import { leakWord, protectionWord } from "./protection-word";

/** Which passwords somebody should change, and how to change each of them. */
export function SecurityPage() {
	const { m } = useI18n();
	const report = usePasswordReport();
	if (!report)
		return (
			<>
				<AsideTitle title={m.security()} />
				<LoadingRows label={m.security_looking()} />
			</>
		);
	if (report.total === 0)
		return (
			<>
				<AsideTitle title={m.security()} />
				<QuietPlace sign={<IconShield />}>{m.security_nothing()}</QuietPlace>
			</>
		);
	return report.toDo === 0 ? (
		<AllStrong total={report.total} />
	) : (
		<>
			<ToDo report={report} />
			<LeakState />
			<LostDevice />
		</>
	);
}

/** There is nothing to change. Whether a password is in a leak is only said if all of them were checked. */
function AllStrong({ total }: { total: number }) {
	const { m } = useI18n();
	const { isComplete } = useLeakCheck();
	if (isComplete)
		return (
			<>
				<QuietPlace
					isGood
					isPageTitle
					sign={<IconShieldCheck />}
					title={m.security_all_good()}
				>
					{total === 1
						? m.security_all_checked_one()
						: m.security_all_checked({ count: total })}
				</QuietPlace>
				<LeakState isCentered />
			</>
		);
	return (
		<>
			<AsideTitle title={m.security_all_strong()} />
			<AsideLead>
				{total === 1
					? m.security_all_good_one()
					: m.security_all_good_text({ count: total })}
			</AsideLead>
			<LeakQuestion />
			<LeakState />
			<LostDevice />
		</>
	);
}

function ToDo({ report }: { report: PasswordReport }) {
	const { m } = useI18n();
	const { focusSearch } = useFrame();
	const { openId, open, close } = useOpenItem();
	const { isComplete } = useLeakCheck();
	const { waitingFor } = useMadePasswords();
	useWordAboutWaiting(openId, waitingFor);
	const items = report.groups.flatMap(({ items }) => items);
	const title =
		report.toDo === 1
			? m.security_change_one()
			: m.security_change({ count: report.toDo });
	return (
		<CardList
			openId={items.some(({ id }) => id === openId) ? openId : null}
			onClose={close}
			onLeaveTop={focusSearch}
			className="relative"
		>
			<AsideTitle title={title} />
			<AsideLead>
				{report.total === 1
					? isComplete
						? m.security_lead_checked_one()
						: m.security_lead_one()
					: isComplete
						? m.security_lead_checked({ count: report.total })
						: m.security_lead({ count: report.total })}
			</AsideLead>
			<LeakQuestion />
			{report.groups.map((group) => (
				<Group
					key={group.items[0].id}
					group={group}
					openIndex={group.items.findIndex(({ id }) => id === openId)}
				>
					{(item) => (
						<PasswordRow
							key={item.id}
							item={item}
							waits={waitingFor(item) !== undefined}
							isLeaked={group.problem === "leaked"}
							onOpen={() => (item.id === openId ? close() : open(item.id))}
							card={
								item.id === openId
									? {
											under: <ItemUnder item={item} />,
											content: <ChangePassword item={item} onSaved={close} />,
											onClose: close,
											testId: "change-password-card",
										}
									: null
							}
						/>
					)}
				</Group>
			))}
		</CardList>
	);
}

function Group({
	group: { problem, items, isAlsoWeak },
	...rows
}: {
	group: PasswordGroup;
} & Pick<ComponentProps<typeof LongPaper<Item>>, "openIndex" | "children">) {
	const { m } = useI18n();
	const { vaultById } = useItems();
	const [first] = items;
	// Inside one Vault the heading says it, and the rows do not have to.
	const vault =
		items.every(({ vaultId }) => vaultId === first.vaultId) &&
		vaultById.get(first.vaultId)?.name;
	const count = items.length;
	const heading =
		problem === "leaked"
			? m.security_leaked()
			: problem === "weak"
				? m.security_guessable()
				: [
						vault
							? m.security_same_in({ count, vault })
							: m.security_same({ count }),
						isAlsoWeak
							? m.security_same_weak()
							: count === 2
								? m.security_same_one_is_enough()
								: ".",
					].join("");
	return (
		<section>
			<PaperHeading>{heading}</PaperHeading>
			<LongPaper aria-label={heading} entries={items} {...rows} />
		</section>
	);
}

function PasswordRow({
	item,
	waits,
	isLeaked,
	onOpen,
	card,
}: {
	item: Item;
	/** Somebody has taken a new password along, and nobody has said that it is set. */
	waits: boolean;
	isLeaked: boolean;
	onOpen: () => void;
	card: RowCard | null;
}) {
	const { m } = useI18n();
	const { names, vaultById } = useItems();
	const vault = vaultById.get(item.vaultId)?.name;
	const isTwinHere = names.hasTwinInVault(item);
	return (
		<Row
			id={item.id}
			testId="password-row"
			picture={<ItemTile item={item} />}
			title={
				<>
					{item.title}
					{!card && vault && names.hasTwin(item) && !isTwinHere && (
						<span className="font-normal text-ink-quiet">
							{" "}
							{m.trash_in({ vault })}
						</span>
					)}
				</>
			}
			titleText={item.title}
			columns="grid-cols-[var(--spacing-tile)_minmax(0,1fr)_minmax(0,1.45fr)_auto]"
			detail={
				waits ? (
					<span className="text-ink">{m.change_waits()}</span>
				) : isLeaked ? (
					<span className="flex min-w-0 items-center gap-1.5 phone:flex-wrap">
						<IconTriangleAlert className="size-3.5 shrink-0 text-danger-ink" />
						<span className="font-medium text-danger-ink">
							{m.security_in_leak()}
						</span>
						<span className="truncate text-ink-quiet phone:hidden">
							{leakWord(item)}
						</span>
					</span>
				) : (
					[isTwinHere && names.detail(item), protectionWord(item)]
						.filter(Boolean)
						.join(", ")
				)
			}
			actions={
				<span className="pointer-events-none flex items-center gap-2 font-medium text-ink-soft text-small transition-colors group-hover/row:text-ink">
					{m.security_change_it()}
					<IconChevronDown className="size-3.5 text-ink-quiet" />
				</span>
			}
			onOpen={onOpen}
			card={card}
		/>
	);
}

/** Whoever closes the card after they have taken the new password along learns that it is still here. */
function useWordAboutWaiting(
	openId: string | null,
	waitingFor: (item: Item) => string | undefined,
) {
	const { m } = useI18n();
	const toast = useToast();
	const { items } = useItems();
	const lastId = useRef(openId);
	useEffect(() => {
		const last = items.find(({ id }) => id === lastId.current);
		if (openId === null && last && waitingFor(last))
			toast(m.change_waits_here());
		lastId.current = openId;
	});
}

/** Somebody who comes here because something went wrong may look for this. */
function LostDevice() {
	const { m } = useI18n();
	return (
		<p
			data-moves
			className="steps-back flex items-center gap-1.5 px-inset py-5 text-ink-quiet text-small"
		>
			<IconLaptop />
			{m.security_lost_device()}
			<Link
				to="/settings"
				search={{ setting: "devices" }}
				className="ml-1 rounded-in text-ink-soft underline decoration-line-strong underline-offset-[0.1875rem] hover:text-ink"
			>
				{m.security_sign_out_there()}
			</Link>
		</p>
	);
}
