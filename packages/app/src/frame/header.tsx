import { useI18n } from "@bittery/i18n/react";
import { Button, cn, Wordmark } from "@bittery/ui";
import { IconPlus } from "@bittery/ui/icons";
import { Link, useLocation } from "@tanstack/react-router";
import { useItemActions } from "../items/item-actions";
import { usePasswordReport } from "../security/password-reports";
import { AccountMenu } from "./account-menu";
import { isAside, places } from "./places";

export function Header() {
	const { m } = useI18n();
	const { create } = useItemActions();
	return (
		<header className="app-header">
			<div className="flex min-w-0 items-center gap-2.5 columns:gap-0 phone:hidden">
				<Link
					to="/vaults"
					aria-label={m.nav_home()}
					className="hidden rounded-in p-1.5 text-brand columns:-ml-1.5 columns:block columns:w-[calc(var(--frame-left)-0.375rem)] columns:pl-[calc(0.375rem+var(--window-buttons))]"
				>
					<Wordmark className="block h-6 w-auto translate-y-[6%]" />
				</Link>
				<Places />
			</div>
			<div className="col-start-3 flex items-center justify-end gap-2.5 shelf:gap-4 phone:col-start-auto">
				<Button
					onClick={() => create()}
					data-testid="new-item-button"
					className="phone:hidden columns:h-9 columns:pr-3.5 columns:pl-3 max-columns:px-2"
				>
					<IconPlus />
					<span className="max-columns:sr-only">{m.item_new()}</span>
				</Button>
				<AccountMenu />
			</div>
		</header>
	);
}

const useIsAside = () =>
	useLocation({ select: ({ pathname }) => isAside(pathname) });

function Places() {
	const { m } = useI18n();
	const toDo = usePasswordReport()?.toDo ?? 0;
	const isElsewhere = useIsAside();
	return (
		<nav
			aria-label={m.nav_places()}
			className="flex columns:ml-0.5 columns:gap-1.5 shelf:ml-0"
		>
			{places.map(({ to, label }) => {
				const word = label(m);
				return (
					<Link
						key={to}
						to={to}
						activeOptions={{ includeSearch: false, exact: isElsewhere }}
						className="inline-flex h-7 items-center whitespace-nowrap rounded-full px-2 font-quiet text-ink-soft text-small transition-colors hover:bg-hover hover:text-ink aria-[current]:bg-transparent aria-[current]:font-semibold aria-[current]:text-ink columns:h-9 columns:px-2.5 columns:text-row shelf:px-3"
					>
						{/* The bold word has its room from the start, so its neighbours never move. */}
						<span
							data-word={word}
							className="inline-grid after:invisible after:h-0 after:overflow-hidden after:font-semibold after:content-[attr(data-word)]"
						>
							{word}
						</span>
						{to === "/security" && toDo > 0 && (
							<span
								role="img"
								aria-label={m.security_to_do({ count: toDo })}
								className="ml-2 inline-grid h-4.5 min-w-4.5 place-items-center rounded-full bg-quiet-strong px-1.5 font-strong text-ink text-tiny tabular-nums tracking-normal"
							>
								{toDo}
							</span>
						)}
					</Link>
				);
			})}
		</nav>
	);
}

/** On the phone the same places float at the bottom, for the thumb. */
export function Dock({ isHidden }: { isHidden: boolean }) {
	const { m } = useI18n();
	const { create } = useItemActions();
	const isElsewhere = useIsAside();
	const look =
		"pointer-events-auto h-15 rounded-full bg-lift bg-sheet shadow-float";
	return (
		<nav
			aria-label={m.nav_places()}
			className={cn("app-dock", isHidden && "hidden!")}
		>
			<div className={cn(look, "grid grid-cols-3 p-1")}>
				{places.map(({ to, label, Sign }) => (
					<Link
						key={to}
						to={to}
						activeOptions={{ includeSearch: false, exact: isElsewhere }}
						className="grid content-center justify-items-center gap-1 rounded-full font-medium text-ink-quiet text-tiny leading-[1.45] tracking-normal transition-colors aria-[current]:bg-quiet aria-[current]:text-ink"
					>
						<Sign className="size-6 stroke-[1.6]" />
						{label(m)}
					</Link>
				))}
			</div>
			<button
				type="button"
				onClick={() => create()}
				aria-label={m.item_new()}
				className={cn(look, "grid w-15 place-items-center active:scale-96")}
			>
				<IconPlus className="size-6 stroke-[1.8]" />
			</button>
		</nav>
	);
}
