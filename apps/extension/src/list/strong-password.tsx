import { Button, IconButton, Switch } from "@bittery/ui";
import {
	IconCircleMinus,
	IconKey,
	IconPlus,
	IconSlidersHorizontal,
} from "@bittery/ui/icons";
import { useId, useState } from "react";
import { useI18n } from "@/providers/i18n-provider";
import type { Really } from "./use-seen";

const SHORTEST = 8;
const STEP = 2;

/** At a field for a new password. What it is, is made after the click and never shown here. */
export function StrongPassword({
	length: usual,
	longest,
	really,
	onUse,
	onClose,
}: {
	length: number;
	longest: number;
	really: Really;
	onUse: (length: number, symbols: boolean) => void;
	onClose: () => void;
}) {
	const { m } = useI18n();
	const [length, setLength] = useState(usual);
	const [symbols, setSymbols] = useState(true);
	const [isOpen, setIsOpen] = useState(false);
	const switchId = useId();
	return (
		<div
			role="menu"
			tabIndex={-1}
			onKeyDown={({ key }) => {
				if (key === "Escape") onClose();
			}}
		>
			<button
				type="button"
				role="menuitem"
				onClick={really(() => onUse(length, symbols))}
				className="flex min-h-12 w-full items-center gap-2.5 rounded-in px-2 text-left outline-none hover:bg-hover focus-visible:bg-hover focus-visible:shadow-ring"
			>
				<span className="grid size-8 shrink-0 place-items-center rounded-in bg-quiet text-accent-ink">
					<IconKey />
				</span>
				<span className="min-w-0 flex-1">
					<span className="block truncate font-medium text-row leading-5">
						{m.list_strong()}
					</span>
					<span className="block truncate text-ink-soft text-small leading-4.5">
						{m.list_strong_note({ count: length })}
					</span>
				</span>
			</button>
			{isOpen ? (
				<div className="grid gap-1 px-2 py-1 text-ink-soft text-small">
					<div className="flex min-h-8 items-center">
						<span className="flex-1">{m.form_password_length()}</span>
						<IconButton
							autoFocus
							label={m.list_shorter()}
							disabled={length <= SHORTEST}
							onClick={() => setLength(Math.max(SHORTEST, length - STEP))}
						>
							<IconCircleMinus />
						</IconButton>
						<output className="w-7 text-center font-medium text-ink tabular-nums">
							{length}
						</output>
						<IconButton
							label={m.list_longer()}
							disabled={length >= longest}
							onClick={() => setLength(Math.min(longest, length + STEP))}
						>
							<IconPlus />
						</IconButton>
					</div>
					<label htmlFor={switchId} className="flex min-h-8 items-center">
						<span className="flex-1">{m.form_password_symbols()}</span>
						<Switch
							id={switchId}
							checked={symbols}
							onCheckedChange={setSymbols}
						/>
					</label>
				</div>
			) : (
				<Button
					variant="quiet"
					onClick={() => setIsOpen(true)}
					className="my-0.5 w-full justify-start"
				>
					<IconSlidersHorizontal />
					{m.list_strong_options()}
				</Button>
			)}
		</div>
	);
}
