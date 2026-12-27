import { labelOf, OtherAccounts } from "@bittery/app/for-extension";
import { useRuntimeSession } from "@bittery/client-runtime/react";
import { useI18n } from "@bittery/i18n/react";
import { Menu, MenuContent, MenuSeparator, MenuTrigger } from "@bittery/ui";
import type { ReactNode } from "react";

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
	const { accounts, accountId } = useRuntimeSession();
	const account = accounts.find((it) => it.accountId === accountId);
	if (!account) return null;
	const name = account.displayIdentity?.name ?? "";
	return (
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
			</MenuContent>
		</Menu>
	);
}
