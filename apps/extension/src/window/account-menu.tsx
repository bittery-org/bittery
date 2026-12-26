import {
	LogOutQuestion,
	labelOf,
	OtherAccounts,
} from "@bittery/app/for-extension";
import {
	useRuntimeClient,
	useRuntimeSession,
} from "@bittery/client-runtime/react";
import { useI18n } from "@bittery/i18n/react";
import {
	Menu,
	MenuContent,
	MenuItem,
	MenuSeparator,
	MenuTrigger,
} from "@bittery/ui";
import { IconLogOut } from "@bittery/ui/icons";
import { type ReactNode, useState } from "react";

/** Who is here, the other Accounts of this browser, and the way out. */
export function AccountMenu({
	trigger,
	onAdd,
	children,
}: {
	/** What stands on the button. */
	trigger: ReactNode;
	onAdd: () => void;
	/** What else belongs into it while the Account is open. */
	children?: ReactNode;
}) {
	const { m } = useI18n();
	const runtime = useRuntimeClient();
	const { accounts, accountId } = useRuntimeSession();
	const [isLeaving, setIsLeaving] = useState(false);
	const account = accounts.find((it) => it.accountId === accountId);
	if (!account) return null;
	const name = account.displayIdentity?.name ?? "";
	return (
		<>
			<Menu>
				<MenuTrigger
					aria-label={m.nav_account({ name })}
					className="rounded-full"
				>
					{trigger}
				</MenuTrigger>
				<MenuContent>
					<div className="w-65 px-3 pt-2 pb-1.5">
						<b className="block font-strong">{name}</b>
						<span className="text-ink-soft text-small">
							{labelOf(account, accounts)}
						</span>
					</div>
					<MenuSeparator />
					{/* The small window has no room for a heading above one or two of them. */}
					<div className="contents [&>p]:sr-only">
						<OtherAccounts onAdd={onAdd} onChoose={(choose) => choose()} />
					</div>
					<MenuSeparator />
					{children}
					<MenuItem onClick={() => setIsLeaving(true)}>
						<IconLogOut />
						{m.nav_menu_log_out()}
					</MenuItem>
				</MenuContent>
			</Menu>
			<LogOutQuestion
				open={isLeaving}
				onOpenChange={setIsLeaving}
				onDone={() => {
					const [next] = runtime.session().getSnapshot().accounts;
					runtime.selectAccount(next?.accountId ?? null);
				}}
			/>
		</>
	);
}
