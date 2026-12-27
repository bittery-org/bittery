import { useI18n } from "@bittery/i18n/react";
import { IconButton, Switch } from "@bittery/ui";
import {
	IconMinus,
	IconPasskey,
	IconPlus,
	IconSlidersHorizontal,
} from "@bittery/ui/icons";
import { useId, useState } from "react";
import { MenuRow, MoreRow } from "./menu-row";

const SHORTEST = 8;
const STEP = 2;

const line =
	"relative flex min-h-11 items-center px-(--row-edge) before:absolute before:inset-x-(--row-edge) before:top-0 before:h-px before:bg-line first:before:hidden";

/** At a field for a new password. What it is, is made after the click and never shown here. */
export function StrongPassword({
	length: usual,
	longest,
	onUse,
	onClose,
}: {
	length: number;
	longest: number;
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
				sign={<IconPasskey />}
				title={m.list_strong()}
				note={m.list_strong_note({ count: length })}
				onClick={() => onUse(length, symbols)}
			/>
			{isOpen ? (
				<div>
					<div className={line}>
						<span className="flex-1">{m.form_password_length()}</span>
						<span className="-mr-1.5 flex items-center">
							<IconButton
								autoFocus
								label={m.list_shorter()}
								disabled={length <= SHORTEST}
								onClick={() => setLength(Math.max(SHORTEST, length - STEP))}
							>
								<IconMinus />
							</IconButton>
							<output className="w-7 text-center font-medium tabular-nums">
								{length}
							</output>
							<IconButton
								label={m.list_longer()}
								disabled={length >= longest}
								onClick={() => setLength(Math.min(longest, length + STEP))}
							>
								<IconPlus />
							</IconButton>
						</span>
					</div>
					<label htmlFor={switchId} className={line}>
						<span className="flex-1">{m.form_password_symbols()}</span>
						<Switch
							id={switchId}
							checked={symbols}
							onCheckedChange={setSymbols}
						/>
					</label>
				</div>
			) : (
				<MoreRow
					sign={<IconSlidersHorizontal />}
					onClick={() => setIsOpen(true)}
				>
					{m.list_strong_options()}
				</MoreRow>
			)}
		</div>
	);
}
