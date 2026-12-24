import { cn, getAccountLabel } from "../lib/utils";
import { Avatar } from "./avatar";

/**
 * Structurally typed so every surface (switcher, dialogs, move targets) can pass
 * whatever account shape it holds without importing a runtime account type.
 */
export interface AccountAvatarAccount {
	email: string;
	name?: string | null;
	teamName?: string | null;
	teamAvatarUrl?: string | null;
}

export interface AccountAvatarProps {
	account: AccountAvatarAccount | null | undefined;
	size?: "xs" | "sm" | "md" | "lg";
	className?: string;
}

const sizes = {
	xs: "size-5 text-[9px]",
	sm: "size-6 text-[10px]",
	md: "size-8",
	lg: "size-10 text-small",
};

/** An Account, with the picture of its Team if there is one. */
export function AccountAvatar({
	account,
	size = "md",
	className,
}: AccountAvatarProps) {
	return (
		<Avatar
			name={account ? getAccountLabel(account) : "?"}
			picture={account?.teamAvatarUrl}
			className={cn(sizes[size], className)}
		/>
	);
}
