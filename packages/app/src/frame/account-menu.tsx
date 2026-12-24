import { errorText } from "@bittery/client-runtime/presentation";
import {
	useRuntimeAccountIdentity,
	useRuntimeClient,
	useRuntimeCurrentUser,
	useRuntimeSession,
} from "@bittery/client-runtime/react";
import { useI18n } from "@bittery/i18n/react";
import {
	Avatar,
	Menu,
	MenuContent,
	MenuItem,
	MenuSeparator,
	MenuTrigger,
	toast,
} from "@bittery/ui";
import {
	IconChevronDown,
	IconHistory,
	IconLink,
	IconLock,
	IconLogOut,
	IconSettings,
	IconTrash,
} from "@bittery/ui/icons";
import { useNavigate } from "@tanstack/react-router";
import { labelOf, OtherAccounts } from "../account/other-accounts";
import { usePlatform } from "../platform";
import { useLeave } from "./leaving";

/** Locks every open Account of this Device. The app leaves the page as soon as Core says so. */
export function useLock() {
	const runtime = useRuntimeClient();
	const leave = useLeave();
	return () =>
		leave(() => {
			for (const { accountId, access } of runtime.session().getSnapshot()
				.accounts)
				if (access === "unlocked")
					void runtime
						.lock(accountId)
						.catch((error) => toast.error(errorText(error)));
		});
}

/** The person: what belongs to them, and the way out. */
export function AccountMenu() {
	const { m } = useI18n();
	const navigate = useNavigate();
	const lock = useLock();
	const leave = useLeave();
	const { onLogOut, onAddAccount } = usePlatform();
	// Local identity: the menu still names the person offline.
	const me = useRuntimeAccountIdentity();
	const name = me?.name || m.nav_user_default_name();
	const { accounts, accountId } = useRuntimeSession();
	const account = accounts.find((account) => account.accountId === accountId);
	const own = account ? labelOf(account, accounts) : me?.email;
	const current = useRuntimeCurrentUser();
	const role = current.status === "ready" ? current.data.role : undefined;
	return (
		<Menu>
			<MenuTrigger
				aria-label={m.nav_account({ name })}
				data-testid="user-menu"
				className="-mr-2 inline-flex h-9 items-center gap-2 rounded-full pr-2 pl-1 font-medium text-ink-soft text-small transition-colors hover:bg-hover hover:text-ink data-popup-open:bg-hover data-popup-open:text-ink phone:m-0 phone:size-11 phone:p-0"
			>
				<Avatar
					name={name}
					className="phone:size-11 phone:bg-lift phone:bg-sheet phone:text-small phone:shadow-float"
				/>
				<span className="hidden columns:inline">{name.split(" ")[0]}</span>
				<IconChevronDown className="size-3.5 text-ink-quiet phone:hidden" />
			</MenuTrigger>
			<MenuContent>
				<div className="px-2.5 py-2 phone:px-3.5">
					<b className="block font-strong">{name}</b>
					<span className="text-ink-quiet text-small">{own}</span>
				</div>
				<MenuSeparator />
				{onAddAccount && (
					<>
						<OtherAccounts
							onAdd={() => leave(onAddAccount)}
							onChoose={(choose) =>
								leave(() => {
									// The Vault or the Item in the address belongs to the Account before.
									void navigate({ to: "/vaults" });
									choose();
								})
							}
						/>
						<MenuSeparator />
					</>
				)}
				<MenuItem onClick={() => navigate({ to: "/settings" })}>
					<IconSettings />
					{m.settings()}
				</MenuItem>
				{(role === "owner" || role === "admin") && (
					<MenuItem
						onClick={() =>
							navigate({ to: "/admin", search: { tab: "people" } })
						}
					>
						<IconHistory />
						{m.nav_item_admin()}
					</MenuItem>
				)}
				<MenuItem
					onClick={() => navigate({ to: "/vaults/links" })}
					className="columns:hidden"
				>
					<IconLink />
					{m.item_share_history()}
				</MenuItem>
				<MenuItem
					onClick={() => navigate({ to: "/vaults/trash" })}
					className="columns:hidden"
				>
					<IconTrash />
					{m.trash()}
				</MenuItem>
				<MenuSeparator />
				<MenuItem onClick={lock} data-testid="lock-button">
					<IconLock />
					{m.lock()}
				</MenuItem>
				<MenuItem onClick={onLogOut} data-testid="sign-out-button">
					<IconLogOut />
					{m.nav_menu_log_out()}
				</MenuItem>
			</MenuContent>
		</Menu>
	);
}
