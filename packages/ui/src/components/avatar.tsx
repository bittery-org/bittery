import { useState } from "react";
import { cn, getInitials } from "../lib/utils";

/** A person or a team: a picture if there is one, else the initials. */
export function Avatar({
	name,
	picture,
	className,
}: {
	name: string;
	picture?: string | null;
	className?: string;
}) {
	const [broken, setBroken] = useState<string | null>(null);
	return (
		<span
			aria-hidden
			className={cn(
				"grid size-tile shrink-0 select-none place-items-center overflow-hidden rounded-full bg-linear-to-b from-[oklch(0.96_0.003_285)] to-[oklch(0.9_0.006_285)] font-semibold text-[oklch(0.35_0.015_285)] text-mark tracking-normal shadow-tile dark:from-[oklch(0.36_0.012_285)] dark:to-[oklch(0.29_0.012_285)] dark:text-[oklch(0.93_0.005_285)]",
				className,
			)}
		>
			{picture && picture !== broken ? (
				<img
					src={picture}
					alt=""
					onError={() => setBroken(picture)}
					className="size-full object-cover"
				/>
			) : (
				getInitials(name)
			)}
		</span>
	);
}
