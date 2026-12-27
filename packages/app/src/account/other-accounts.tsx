import {
	useRuntimeClient,
	useRuntimeSession,
} from "@bittery/client-runtime/react";
import { useI18n } from "@bittery/i18n/react";
import { Avatar, MenuItem, MenuLabel } from "@bittery/ui";
import { IconLock, IconPlus } from "@bittery/ui/icons";
import { useQueryClient } from "@tanstack/react-query";
import { serverLabel } from "../local-server";

type Account = ReturnType<typeof useRuntimeSession>["accounts"][number];

/** The address of the person, and the Server too when the address alone would not tell. */
export function labelOf(account: Account, all: readonly Account[]): string {
	const email = account.displayIdentity?.email ?? "";
	const hasTwin = all.some(
		(other) =>
			other.accountId !== account.accountId &&
			other.displayIdentity?.email === email,
	);
	const serverUrl = account.displayIdentity?.serverUrl;
	return hasTwin && serverUrl ? `${email}, ${serverLabel(serverUrl)}` : email;
}

/** In a menu: whoever else has an Account on this Device, and the way to one more. */
export function OtherAccounts({
	onChoose,
	onAdd,
}: {
	/** Runs before the change, and does it when nothing would be lost. */
	onChoose: (choose: () => void) => void;
	onAdd: () => void;
}) {
	const { m } = useI18n();
	const runtime = useRuntimeClient();
	const queryClient = useQueryClient();
	const { accounts, accountId } = useRuntimeSession();
	const others = accounts.filter((account) => account.accountId !== accountId);
	return (
		<>
			{others.length > 0 && <MenuLabel>{m.accounts_other()}</MenuLabel>}
			{others.map((account) => (
				<MenuItem
					key={account.accountId}
					data-testid="other-account"
					data-access={account.access}
					className="h-11"
					onClick={() =>
						onChoose(() => {
							// What a page has read belongs to the Account before.
							queryClient.clear();
							runtime.selectAccount(account.accountId);
						})
					}
				>
					<Avatar
						name={
							account.displayIdentity?.name || account.displayIdentity?.email
						}
						className="size-7"
					/>
					<span className="grid min-w-0 flex-1 leading-4.5">
						<span className="truncate font-medium">
							{account.displayIdentity?.name}
						</span>
						<span className="truncate text-ink-quiet text-tiny tracking-normal">
							{labelOf(account, accounts)}
						</span>
					</span>
					{account.access !== "unlocked" && (
						<IconLock aria-label={m.account_is_locked()} className="size-3.5" />
					)}
				</MenuItem>
			))}
			<MenuItem onClick={onAdd} data-testid="add-account">
				<IconPlus />
				{m.account_add()}
			</MenuItem>
		</>
	);
}
