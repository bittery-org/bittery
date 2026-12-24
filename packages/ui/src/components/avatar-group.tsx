import { cn } from "../lib/utils";
import { AccountAvatar, type AccountAvatarAccount } from "./account-avatar";

const sizes = {
	sm: "size-6",
	md: "size-8 text-small",
	lg: "size-10 text-small",
};

/** Several Accounts, and how many more there are. */
export function AccountAvatarGroup({
	accounts,
	maxVisible = 2,
	size = "md",
	className,
}: {
	accounts: (AccountAvatarAccount & { accountId: string })[];
	maxVisible?: number;
	size?: "sm" | "md" | "lg";
	className?: string;
}) {
	const more = accounts.length - maxVisible;
	return (
		<div className={cn("flex -space-x-2 *:ring-2 *:ring-page", className)}>
			{accounts.slice(0, maxVisible).map((account) => (
				<AccountAvatar key={account.accountId} account={account} size={size} />
			))}
			{more > 0 && (
				<span
					className={cn(
						"grid place-items-center rounded-full bg-key text-ink-soft",
						sizes[size],
					)}
				>
					+{more}
				</span>
			)}
		</div>
	);
}
