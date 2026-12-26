import { Button, cn, Tile } from "@bittery/ui";
import type { ComponentProps, ReactNode } from "react";
import { RowWords, rowLine, rowLook } from "@/look/row";

type Press = Pick<ComponentProps<"button">, "onClick">;

/** Something to do at a field that is no entry: its sign, what it does, and below that what it is for. */
export const MenuRow = ({
	sign,
	title,
	note,
	onClick,
}: Press & {
	sign: ReactNode;
	title: string;
	note?: string | false;
}) => (
	<button
		type="button"
		role="menuitem"
		data-row=""
		onClick={onClick}
		className={cn(rowLook, rowLine)}
	>
		<Tile name="" sign={sign} />
		<RowWords title={title} note={note} />
	</button>
);

/** The way to something else, below the rows. Its sign stands below their pictures. */
export const MoreRow = ({
	sign,
	children,
	onClick,
}: Press & { sign: ReactNode; children: ReactNode }) => (
	<Button
		variant="quiet"
		onClick={onClick}
		className="h-10 w-full justify-start gap-mid rounded-in px-(--row-edge) font-quiet focus-visible:shadow-ring focus-visible:outline-none"
	>
		<span className="grid w-tile shrink-0 place-items-center">{sign}</span>
		{children}
	</Button>
);
