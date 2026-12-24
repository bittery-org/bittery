import { useI18n } from "@bittery/i18n/react";
import {
	Button,
	ChosenField,
	ChosenManyField,
	Field,
	ManyChooser,
} from "@bittery/ui";
import { IconPlus } from "@bittery/ui/icons";
import type { ReactElement, ReactNode } from "react";
import { useItems } from "../items/items-provider";
import { vaultChoices } from "../vaults/vault-look";

/** Several Vaults in a setting. With `null` it says that all of them are meant. */
export function VaultsField({
	label,
	title,
	hint,
	error,
	vaultIds,
	onChange,
}: {
	label: string;
	/** What the list of all Vaults asks: "What should go into the file?" */
	title: string;
	hint?: ReactNode;
	error?: string;
	vaultIds: readonly string[] | null;
	onChange: (vaultIds: string[]) => void;
}) {
	const { m } = useI18n();
	const { sortedVaults } = useItems();
	const options = vaultChoices(sortedVaults);
	const chosen = vaultIds ?? [];
	const chooser = (trigger: ReactElement) => (
		<ManyChooser
			title={title}
			ask={m.vault_find()}
			options={options}
			values={chosen}
			onApply={onChange}
			applyLabel={m.apply()}
			trigger={trigger}
		/>
	);
	return (
		<Field
			label={label}
			hint={hint}
			error={error}
			wordAbove={vaultIds !== null}
		>
			{vaultIds === null ? (
				chooser(
					<ChosenField
						label={label}
						choice={{
							value: "",
							label:
								options.length === 1
									? m.vaults_all_one()
									: m.vaults_all_count({ count: options.length }),
						}}
					/>,
				)
			) : (
				<ChosenManyField
					choices={options.filter(({ value }) => chosen.includes(value))}
					onRemove={(id) => onChange(chosen.filter((other) => other !== id))}
					removeLabel={({ label }) => m.vault_leave_out({ vault: label })}
					addButton={(more) =>
						chooser(
							<Button
								variant="quiet"
								className="h-7 px-2.5 phone:h-9"
								data-testid="choose-vaults-button"
							>
								{more > 0 ? (
									m.vaults_more({ count: more })
								) : (
									<>
										<IconPlus />
										{m.vault()}
									</>
								)}
							</Button>,
						)
					}
				/>
			)}
		</Field>
	);
}
