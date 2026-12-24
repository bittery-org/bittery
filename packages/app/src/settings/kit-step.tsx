import type { EmergencyKit } from "@bittery/client-runtime/client";
import { useI18n } from "@bittery/i18n/react";
import type { ReactNode } from "react";
import type { KeyName } from "../kit/kit-sheet";
import { PrintedKey } from "../kit/kit-sheet";
import { Leaf } from "../kit/leaf";
import { SettingText } from "./setting-row";

/** A step that is about the sheet: its picture at the left, and beside it what to do. */
export function KitStep({
	lead,
	text,
	children,
}: {
	/** The question, or what this is. */
	lead: string;
	text: string;
	children: ReactNode;
}) {
	return (
		<div className="grid grid-cols-[7.5rem_minmax(0,1fr)] items-center gap-6 pb-1 phone:grid-cols-1 phone:gap-5">
			<Leaf isKeyMarked />
			<div className="grid gap-3.5">
				<SettingText className="mb-0">
					<b>{lead}</b> {text}
				</SettingText>
				{children}
			</div>
		</div>
	);
}

/** The keys of a new sheet, the only time they are shown. */
export function KitKeys({ kit }: { kit: EmergencyKit }) {
	const { m } = useI18n();
	const keys: { name: KeyName; label: string; use: string }[] = [
		{
			name: "secretKey",
			label: m.kit_secret_key(),
			use: m.kit_secret_key_why(),
		},
		{
			name: "recoveryKey",
			label: m.kit_recovery_key(),
			use: m.kit_recovery_key_why(),
		},
	];
	return (
		<dl className="my-1 grid gap-4.5 rounded-in bg-well p-4 shadow-well">
			{keys.map(({ name, label, use }) => {
				const key = kit[name];
				return (
					key && (
						<div key={name} className="text-ink-quiet text-small">
							<dt>{label}</dt>
							<dd>
								<PrintedKey
									testId={`kit-${name}`}
									className="my-1 block font-medium font-mono text-base text-ink leading-6.5 tracking-key [font-feature-settings:'zero']"
								>
									{key}
								</PrintedKey>
								{use}
							</dd>
						</div>
					)
				);
			})}
		</dl>
	);
}
