import { useI18n } from "@bittery/i18n/react";
import { CopySign, cn, useCopied, useSecretUntil, WithTip } from "@bittery/ui";
import { IconAtSign, IconCheck, IconPasskey } from "@bittery/ui/icons";
import { useLocation, useParams } from "@tanstack/react-router";
import { type ReactNode, useMemo } from "react";
import { latestFirst } from "../items/arrange";
import { CodeRing } from "../items/code-ring";
import { useCopy, useNextStep } from "../items/copying";
import { ItemTile } from "../items/item-tile";
import { type Item, useItems } from "../items/items-provider";
import { useOneTimeCode } from "../items/one-time-code";
import { useOpenItem } from "../items/open-item";
import { useArrival } from "../items/sorting";
import { type Step, stepLabel, stepsOf } from "../items/steps";

const MOST_QUICK = 5;
const MOST_CODES = 6;

/** What goes fast: signing in with a favorite or what was used last, and the codes that run. */
export function Shelf() {
	const { m } = useI18n();
	const { items } = useItems();
	const { vaultId } = useParams({ strict: false }) as { vaultId?: string };
	const pathname = useLocation({ select: (location) => location.pathname });
	const { usedAt } = useArrival(items, pathname);
	// biome-ignore lint/correctness/useExhaustiveDependencies: `usedAt` answers the same for the same Items
	const { quick, codes } = useMemo(() => {
		const { compare } = new Intl.Collator(undefined, { numeric: true });
		const byName = (a: Item, b: Item) => compare(a.title, b.title);
		const byUse = (a: Item, b: Item) =>
			latestFirst(usedAt(a), usedAt(b)) || byName(a, b);
		const logins = items.filter(({ password }) => password);
		const favorites = logins.filter(({ favorite }) => favorite).sort(byName);
		// On their own page they stand in the list already.
		const quick =
			favorites.length === 0
				? logins.filter((item) => usedAt(item) !== null).sort(byUse)
				: pathname === "/vaults/favorites"
					? []
					: favorites;
		return {
			quick: quick.slice(0, MOST_QUICK),
			codes: items
				.filter(
					(item) => item.totpSecret && (!vaultId || item.vaultId === vaultId),
				)
				.sort(byUse)
				.slice(0, MOST_CODES),
		};
	}, [items, vaultId, pathname]);
	return (
		<aside aria-label={m.shelf()} className="app-shelf steps-back">
			{quick.length > 0 && !vaultId && (
				<Section title={m.shelf_quick()}>
					{quick.map((item) => (
						<QuickLine key={item.id} item={item} />
					))}
				</Section>
			)}
			{codes.length > 0 && (
				<Section title={m.shelf_codes()} end={<CodeRing />}>
					{codes.map((item) => (
						<CodeLine key={item.id} item={item} />
					))}
				</Section>
			)}
		</aside>
	);
}

function Section({
	title,
	end,
	children,
}: {
	title: string;
	end?: ReactNode;
	children: ReactNode;
}) {
	return (
		<section className="[&+&]:mt-4">
			<h2 className="mb-1 flex h-11 items-center justify-between px-3 font-medium text-ink-soft text-small tracking-normal">
				{title}
				{end}
			</h2>
			<ul>{children}</ul>
		</section>
	);
}

const line =
	"group/line relative h-13 rounded-in transition-colors before:absolute before:top-0 before:right-inset before:left-[calc(var(--spacing-inset)+var(--spacing-tile)+0.625rem)] before:h-px before:bg-line first:before:hidden hover:bg-hover hover:before:opacity-0 [li:hover+&]:before:opacity-0";
const inside =
	"grid h-full w-full grid-cols-[var(--spacing-tile)_minmax(0,1fr)_auto] items-center gap-2.5 rounded-in pl-inset text-left text-ink focus-visible:-outline-offset-2";

function QuickLine({ item }: { item: Item }) {
	const { m } = useI18n();
	const { open } = useOpenItem();
	const { names } = useItems();
	const steps = stepsOf(item).filter(
		({ name }) => name === "username" || name === "password",
	);
	return (
		<li className={line}>
			<button
				type="button"
				onClick={() => open(item.id)}
				aria-label={m.item_open({ title: item.title })}
				className={cn(inside, "pr-16.5")}
			>
				<Picture item={item} place={shelfPlace(item, "password")} />
				<Words title={item.title}>{names.detail(item)}</Words>
			</button>
			<span className="absolute inset-y-0 right-1.5 flex items-center">
				{steps.map((step) => (
					<QuickSign key={step.name} item={item} step={step} />
				))}
			</span>
			<Drain place={shelfPlace(item, "password")} />
		</li>
	);
}

/** A copy from here shows here, and not in the list as well. */
const shelfPlace = (item: Item, name: string) => `shelf:${item.id}:${name}`;

function QuickSign({ item, step }: { item: Item; step: Step }) {
	const { m } = useI18n();
	const { copyStep } = useCopy();
	const isNext = useNextStep(item.id) === step.name;
	const place = shelfPlace(item, step.name);
	const label = m.item_copy_step({ label: stepLabel(step.name) });
	return (
		<WithTip text={label} atOnce>
			<button
				type="button"
				aria-label={m.item_copy_step_of({ step: label, title: item.title })}
				onClick={() => void copyStep(item, step, place)}
				{...useCopied(place)}
				className={cn(
					"group/copy grid size-7 place-items-center not-last:-mr-0.5 rounded-full text-ink-rest transition-colors focus-visible:text-ink hover:text-ink! group-hover/line:text-ink-soft data-copied:text-ink!",
					isNext && "bg-key text-brand! shadow-key",
				)}
			>
				<CopySign
					sign={step.name === "username" ? <IconAtSign /> : <IconPasskey />}
				/>
			</button>
		</WithTip>
	);
}

/**
 * A running code is for the person who needs it, not for everybody who sees the screen. It only shows
 * in the line somebody points at.
 */
function CodeLine({ item }: { item: Item }) {
	const { m } = useI18n();
	const { copyStep } = useCopy();
	const code = useOneTimeCode(item);
	const { names } = useItems();
	const step = stepsOf(item).find(({ name }) => name === "code");
	const place = shelfPlace(item, "code");
	const copied = useCopied(place);
	if (!step) return null;
	const label = m.item_copy_step({ label: stepLabel("code") });
	return (
		<li className={line}>
			<button
				type="button"
				onClick={() => void copyStep(item, step, place)}
				aria-label={m.item_copy_step_of({ step: label, title: item.title })}
				{...copied}
				className={cn(inside, "group/copy pr-3.5")}
			>
				<Picture item={item} place={place} />
				{names.hasTwin(item) ? (
					<Words title={item.title}>{names.detail(item)}</Words>
				) : (
					<span className="truncate font-medium text-small">{item.title}</span>
				)}
				<span className="flex items-center gap-2 text-ink-rest group-hover/line:text-ink-soft">
					{copied["data-copied"] ? (
						<span className="animate-rise font-medium text-ink text-small">
							{m.item_code_copied()}
						</span>
					) : (
						<>
							<span className="hidden gap-[0.3em] font-strong text-ink text-value tabular-nums group-hover/line:inline-flex group-focus-visible/copy:inline-flex">
								<span>{code?.[0]}</span>
								<span>{code?.[1]}</span>
							</span>
							<CopySign />
						</>
					)}
				</span>
			</button>
			<Drain place={place} />
		</li>
	);
}

function Words({ title, children }: { title: string; children: string }) {
	return (
		<span className="grid min-w-0 leading-4.5">
			<span className="truncate font-medium text-small">{title}</span>
			<span className="truncate text-ink-quiet text-tiny tracking-normal transition-colors group-hover/line:text-ink">
				{children}
			</span>
		</span>
	);
}

/** The picture turns into a check for as long as the copy lives. */
function Picture({ item, place }: { item: Item; place: string }) {
	const isCopied = useSecretUntil(place) !== null;
	return (
		<span className="loses-color relative grid">
			<ItemTile item={item} />
			<span
				className={cn(
					"absolute inset-0 grid scale-70 place-items-center rounded-mark bg-done text-on-done opacity-0 transition-[opacity,transform] duration-slow ease-move [&_svg]:size-[58%] [&_svg]:stroke-[2.5]",
					isCopied && "scale-100 opacity-100",
				)}
			>
				<IconCheck />
			</span>
		</span>
	);
}

function Drain({ place }: { place: string }) {
	const until = useSecretUntil(place);
	return (
		until !== null && (
			<span
				key={until}
				aria-hidden
				data-keeps-moving
				className="absolute right-inset bottom-0 left-[calc(var(--spacing-inset)+var(--spacing-tile)+0.625rem)] h-0.5 origin-left animate-drain rounded-full bg-brand"
			/>
		)
	);
}
