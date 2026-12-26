import { useI18n } from "@bittery/i18n/react";
import { Button, IconButton, Switch } from "@bittery/ui";
import {
	IconCircleMinus,
	IconKey,
	IconPlus,
	IconSlidersHorizontal,
} from "@bittery/ui/icons";
import { useId, useState } from "react";
import { MenuRow } from "./menu-row";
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
			<MenuRow
				sign={<IconKey />}
				signColor="text-accent-ink"
				title={m.list_strong()}
				note={m.list_strong_note({ count: length })}
				onClick={really(() => onUse(length, symbols))}
			/>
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
