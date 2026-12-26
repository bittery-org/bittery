import { Tooltip } from "@base-ui/react/tooltip";
import type { ReactElement } from "react";
import { shortcutText, spokenShortcut } from "./shortcut";

interface Tip {
	text: string;
	keys?: string;
}

/** One tooltip for the whole app: a list of 1,500 Items would otherwise hold 3,000 of them. */
const tips = Tooltip.createHandle<Tip>();

/** Shows what a sign means. The element names itself for a screen reader as well. */
export function WithTip({
	text,
	keys,
	atOnce = false,
	children,
}: Tip & {
	/** In a row, where the signs are close together. Everywhere else it takes a moment. */
	atOnce?: boolean;
	children: ReactElement;
}) {
	return (
		<Tooltip.Trigger
			handle={tips}
			payload={{ text, keys }}
			delay={atOnce ? 0 : 500}
			aria-keyshortcuts={keys && spokenShortcut(keys)}
			render={children}
		/>
	);
}

/** Stands once in every app, beside the messages. */
export function TipLayer() {
	return (
		<Tooltip.Root handle={tips}>
			{({ payload }) => (
				<Tooltip.Portal>
					<Tooltip.Positioner sideOffset={6} className="z-tip">
						<Tooltip.Popup
							aria-hidden
							className="flex h-7 animate-rise items-center gap-2 whitespace-nowrap rounded-full bg-ink px-2.5 font-medium text-page text-tiny"
						>
							{payload?.text}
							{payload?.keys && (
								<span className="opacity-65">{shortcutText(payload.keys)}</span>
							)}
						</Tooltip.Popup>
					</Tooltip.Positioner>
				</Tooltip.Portal>
			)}
		</Tooltip.Root>
	);
}
