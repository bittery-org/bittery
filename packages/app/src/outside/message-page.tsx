import { Avatar } from "@bittery/ui";
import type { ReactNode } from "react";
import { OutsidePage, PageHead } from "./outside-page";

/** Something stands in the way. It says what, and what to do now. */
export function MessagePage({
	sign,
	title,
	text,
	children,
}: {
	sign: ReactNode;
	title: string;
	text: string;
	/** One main button, and what else there is. */
	children?: ReactNode;
}) {
	return (
		<OutsidePage>
			<Avatar sign={sign} className="mb-4 size-11" />
			<PageHead title={title} hasFocus>
				{text}
			</PageHead>
			{children}
		</OutsidePage>
	);
}
