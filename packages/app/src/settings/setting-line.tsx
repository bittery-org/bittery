import type { ReactNode } from "react";

/** A setting with so few possibilities that all of them stand in its line. It counts at once. */
export function SettingLine({
	name,
	children,
}: {
	name: string;
	children: ReactNode;
}) {
	return (
		<li
			data-moves
			className="steps-back relative flex min-h-13 items-center justify-between gap-4 px-inset text-ink before:absolute before:inset-x-inset before:top-0 before:h-px before:bg-line first:before:hidden phone:flex-col phone:items-stretch phone:gap-2 phone:pt-3 phone:pb-3.5"
		>
			<span className="font-medium">{name}</span>
			{children}
		</li>
	);
}
