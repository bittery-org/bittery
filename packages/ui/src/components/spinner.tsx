import { cn } from "../lib/utils";

/** Whoever shows it says in words what is going on. */
export function Spinner({ className }: { className?: string }) {
	return (
		<span
			aria-hidden
			className={cn(
				"size-4 animate-spinner rounded-full border-2 border-current/30 border-t-current",
				className,
			)}
		/>
	);
}
