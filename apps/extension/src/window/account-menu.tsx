import {
	LogOutQuestion,
	labelOf,
	OtherAccounts,
} from "@bittery/app/for-extension";
import {
	useRuntimeClient,
	useRuntimeSession,
} from "@bittery/client-runtime/react";
import {
	Menu,
	MenuContent,
	MenuItem,
	MenuSeparator,
	MenuTrigger,
} from "@bittery/ui";
import { IconLogOut } from "@bittery/ui/icons";
import { type ReactNode, useState } from "react";
import { useI18n } from "@/providers/i18n-provider";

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
					<div className="px-2.5 py-2">
						<b className="block font-strong">{name}</b>
						<span className="text-ink-quiet text-small">
							{labelOf(account, accounts)}
						</span>
					</div>
					<MenuSeparator />
					<OtherAccounts onAdd={onAdd} onChoose={(choose) => choose()} />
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
