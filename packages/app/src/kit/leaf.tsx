import { cn, LogoSign } from "@bittery/ui";

/** The sheet from far away: that it is one, and where the Secret Key stands on it. */
export function Leaf({ isKeyMarked = false }: { isKeyMarked?: boolean }) {
	const line = (width: string) => (
		<i className={cn("h-1 rounded-full bg-ink/16", width)} />
	);
	return (
		<div
			aria-hidden
			className="light grid h-36 w-30 content-start gap-1.5 rounded-in bg-paper px-3 py-3.5 shadow-raise"
		>
			<LogoSign className="mb-1.5 h-4 w-auto justify-self-start text-brand" />
			{line("w-full")}
			{line("w-2/3")}
			<i
				className={cn(
					"my-1 h-3.5 rounded-[0.25rem]",
					isKeyMarked
						? "bg-brand/30 outline-[1.5px] outline-brand/70"
						: "bg-brand/13",
				)}
			/>
			{line("w-full")}
			{line("w-2/3")}
		</div>
	);
}
