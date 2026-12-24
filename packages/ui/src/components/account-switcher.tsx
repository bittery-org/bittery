"use client";

/**
 * Account Switcher Component
 *
 * Dropdown menu for switching between multiple accounts (desktop/extension).
 * Shows:
 * - List of all added accounts with active indicator
 * - Unlocked status badge
 * - Add Account option
 * - Lock All option
 */

import {
	CheckIcon,
	LockIcon,
	PlusIcon,
	SettingsIcon,
	UsersIcon,
} from "lucide-react";
import type React from "react";
import { useState } from "react";
import { cn, getAccountLabel, hasAccountChoice } from "../lib/utils.js";
import { AccountAvatar } from "./account-avatar.js";
import {
	Menu,
	MenuContent,
	MenuItem,
	MenuLabel,
	MenuSeparator,
	MenuTrigger,
} from "./menu";

export interface AccountSwitcherAccount {
	accountId: string;
	email: string;
	name: string;
	userId: string;
	teamName?: string;
	teamAvatarUrl?: string | null;
}

export interface AccountSwitcherLabels {
	accountsLabel?: string;
	noAccountsAdded?: string;
	manageAccountsLabel?: string;
	addAccountLabel?: string;
	settingsLabel?: string;
	lockAllAccountsLabel?: string;
}

export interface AccountSwitcherProps {
	/** List of all accounts */
	accounts: AccountSwitcherAccount[];

	/** Currently active account ID */
	activeAccountId: string | null;

	/** List of unlocked account IDs (with MUKs in memory) */
	unlockedAccountIds: string[];

	/** Callback when user selects an account */
	onAccountSelect: (accountId: string) => void;

	/** Optional: callback when user clicks "Add Account" */
	onAddAccount?: () => void;

	/** Callback when user clicks "Lock All" */
	onLockAll: () => void;

	/** Optional: show "Lock All" option */
	showLockAll?: boolean;

	/** Optional: show "Manage Accounts" option */
	showManageAccounts?: boolean;

	/** Optional: callback when user clicks "Manage Accounts" */
	onManageAccounts?: () => void;

	/** Optional: show "Add Account" option */
	showAddAccount?: boolean;

	/** Optional: show "Settings" option */
	showSettings?: boolean;

	/** Optional: callback when user clicks "Settings" */
	onSettings?: () => void;

	trigger: React.ReactElement;

	/** Optional: localized/overridden labels */
	labels?: AccountSwitcherLabels;
}

/**
 * Account switcher dropdown for multi-account platforms.
 *
 * @example
 * ```tsx
 * <AccountSwitcher
 *   accounts={accounts}
 *   activeAccountId={activeAccountId}
 *   unlockedAccountIds={unlockedAccountIds}
 *   onAccountSelect={(accountId) => switchAccount.mutate(accountId)}
 *   onAddAccount={() => navigate('/login?add=true')}
 *   onLockAll={() => lockAllAccounts.mutate()}
 * />
 * ```
 */
export function AccountSwitcher({
	accounts,
	activeAccountId,
	unlockedAccountIds,
	onAccountSelect,
	onAddAccount,
	onLockAll,
	showLockAll = true,
	showManageAccounts = false,
	onManageAccounts,
	showAddAccount = true,
	showSettings = false,
	onSettings,
	trigger,
	labels,
}: AccountSwitcherProps) {
	const [open, setOpen] = useState(false);
	const canSwitchAccounts = hasAccountChoice(accounts);
	const resolvedLabels: Required<AccountSwitcherLabels> = {
		accountsLabel: "Accounts",
		noAccountsAdded: "No accounts added",
		manageAccountsLabel: "Manage Accounts",
		addAccountLabel: "Add Account",
		settingsLabel: "Settings",
		lockAllAccountsLabel: "Lock All Accounts",
		...labels,
	};
	const showManageAccountsAction = Boolean(
		showManageAccounts && onManageAccounts,
	);
	const showAddAccountAction = Boolean(showAddAccount && onAddAccount);
	const showSettingsAction = Boolean(showSettings && onSettings);
	const showLockAllAction = Boolean(
		showLockAll && accounts.length > 0 && unlockedAccountIds.length > 0,
	);
	const hasPrimaryActions =
		showManageAccountsAction ||
		showAddAccountAction ||
		showSettingsAction ||
		showLockAllAction;
	const hasActionsBeforeLockAll =
		showManageAccountsAction || showAddAccountAction || showSettingsAction;

	return (
		<Menu open={open} onOpenChange={setOpen}>
			<MenuTrigger render={trigger} />

			<MenuContent align="start" className="relative w-[272px] overflow-hidden">
				<MenuLabel>{resolvedLabels.accountsLabel}</MenuLabel>

				{/* Account list. A lone account is identity, not a choice — it reads
				    the same but does not act like a switch target. */}
				{accounts.map((account) => {
					const isActive = account.accountId === activeAccountId;
					const isUnlocked = unlockedAccountIds.includes(account.accountId);

					const row = (
						<>
							<AccountAvatar account={account} size="sm" />

							<div className="flex min-w-0 flex-1 flex-col">
								<div className="flex items-center gap-1.5">
									<span className="truncate font-medium text-sm leading-tight">
										{getAccountLabel(account)}
									</span>
									{isActive && (
										<CheckIcon className="size-3.5 shrink-0 text-primary drop-shadow-[0_0_4px_var(--color-primary)]" />
									)}
								</div>
								<span className="truncate text-[11px] text-muted-foreground leading-tight">
									{account.email}
								</span>
							</div>

							{/* Quiet lock-state indicator */}
							<span
								aria-hidden
								className={cn(
									"size-1.5 shrink-0 rounded-full",
									isUnlocked
										? "bg-emerald-400 shadow-[0_0_6px_oklch(0.72_0.14_160/0.6)]"
										: "bg-muted-foreground/50",
								)}
							/>
						</>
					);

					return canSwitchAccounts ? (
						<MenuItem
							key={account.accountId}
							onClick={() => onAccountSelect(account.accountId)}
							className="relative flex cursor-pointer items-center gap-2.5 py-1.5"
						>
							{row}
						</MenuItem>
					) : (
						<div
							key={account.accountId}
							className="relative flex items-center gap-2.5 px-2 py-1.5"
						>
							{row}
						</div>
					);
				})}

				{/* No accounts message */}
				{accounts.length === 0 && (
					<div className="px-2 py-6 text-center text-muted-foreground text-sm">
						{resolvedLabels.noAccountsAdded}
					</div>
				)}

				{hasPrimaryActions && <MenuSeparator />}

				{/* Manage Accounts (optional) */}
				{showManageAccountsAction && (
					<MenuItem
						onClick={onManageAccounts!}
						className="flex cursor-pointer items-center gap-2"
					>
						<UsersIcon className="size-4" />
						<span className="text-sm">
							{resolvedLabels.manageAccountsLabel}
						</span>
					</MenuItem>
				)}

				{/* Add Account (optional) */}
				{showAddAccountAction && (
					<MenuItem
						onClick={onAddAccount!}
						className="flex cursor-pointer items-center gap-2"
					>
						<PlusIcon className="size-4" />
						<span className="text-sm">{resolvedLabels.addAccountLabel}</span>
					</MenuItem>
				)}

				{/* Settings (optional) */}
				{showSettingsAction && (
					<MenuItem
						onClick={onSettings!}
						className="flex cursor-pointer items-center gap-2"
					>
						<SettingsIcon className="size-4" />
						<span className="text-sm">{resolvedLabels.settingsLabel}</span>
					</MenuItem>
				)}

				{showLockAllAction && hasActionsBeforeLockAll && <MenuSeparator />}

				{/* Lock All */}
				{showLockAllAction && (
					<MenuItem
						onClick={onLockAll}
						className="flex cursor-pointer items-center gap-2"
					>
						<LockIcon className="size-4" />
						<span className="text-sm">
							{resolvedLabels.lockAllAccountsLabel}
						</span>
					</MenuItem>
				)}
			</MenuContent>
		</Menu>
	);
}
