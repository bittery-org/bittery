import { useRuntimeItemsView } from "@bittery/client-runtime/react";
import { useI18n } from "@bittery/i18n/react";
import {
	Avatar,
	Button,
	ChosenManyField,
	Dialog,
	DialogContent,
	DialogHeader,
	DialogTitle,
	FieldGroup,
	ManyChooser,
} from "@bittery/ui";
import { IconPlus } from "@bittery/ui/icons";
import { useNavigate } from "@tanstack/react-router";
import { useState } from "react";
import { useTeamPeople } from "../team/use-team";
import { useGiveAccess } from "./give-access";
import { firstNameOf, peopleWord } from "./people";
import { useMakeVault } from "./use-make-vault";
import { VaultForm } from "./vault-form";

const look = "w-[min(32rem,100%-2rem)] [--form-label:6.25rem]";
export const vaultDialogLook = look;

/** Makes a Vault and goes there. Whoever is to see it gets it as soon as the Server has it. */
export function NewVaultDialog({
	open,
	onOpenChange,
}: {
	open: boolean;
	onOpenChange: (open: boolean) => void;
}) {
	const { m } = useI18n();
	return (
		<Dialog open={open} onOpenChange={onOpenChange}>
			<DialogContent
				className={look}
				initialFocus={() => document.getElementById("vault-name")}
				data-testid="new-vault-dialog"
			>
				<DialogHeader>
					<DialogTitle>{m.vault_new()}</DialogTitle>
				</DialogHeader>
				<NewVault onDone={() => onOpenChange(false)} />
			</DialogContent>
		</Dialog>
	);
}

function NewVault({ onDone }: { onDone: () => void }) {
	const { m } = useI18n();
	const navigate = useNavigate();
	const makeVault = useMakeVault();
	const { give } = useGiveAccess();
	const people = useTeamPeople();
	const { nextVaultColor } = useRuntimeItemsView();
	const [chosen, setChosen] = useState<string[]>([]);
	return (
		<VaultForm
			start={{
				name: "",
				color: nextVaultColor ?? "teal",
				icon: "folder",
				shortForm: "",
				picture: null,
			}}
			saveLabel={m.vault_make()}
			testId="vault-form"
			onCancel={onDone}
			onSave={async ({ picture, ...look }) => {
				const vaultId = await makeVault(
					{
						...look,
						picture: picture instanceof File ? picture : undefined,
						isShared: chosen.length > 0,
					},
					(vaultId) => {
						if (chosen.length > 0)
							void give({
								people: people.filter(({ userId }) => chosen.includes(userId)),
								vaults: [{ vaultId, name: look.name, role: "member" }],
							});
					},
				);
				if (!vaultId) return;
				onDone();
				await navigate({ to: "/vaults/$vaultId", params: { vaultId } });
			}}
		>
			{people.length > 0 && (
				<Access people={people} chosen={chosen} onChange={setChosen} />
			)}
		</VaultForm>
	);
}

/** Who sees the Vault besides the person who makes it. */
function Access({
	people,
	chosen,
	onChange,
}: {
	people: ReturnType<typeof useTeamPeople>;
	chosen: string[];
	onChange: (userIds: string[]) => void;
}) {
	const { m } = useI18n();
	const options = people.map(({ userId, name, email }) => ({
		value: userId,
		label: name,
		detail: email,
		sign: <Avatar name={name} className="size-6 text-[0.5625rem]" />,
	}));
	const names = people
		.filter(({ userId }) => chosen.includes(userId))
		.map(({ name }) => firstNameOf(name));
	return (
		<FieldGroup
			hasLines
			label={m.vault_access()}
			hint={
				names.length === 0
					? m.vault_access_only_you()
					: names.length === 1
						? m.vault_access_one({ person: names[0] ?? "" })
						: m.vault_access_many({ people: peopleWord(names) })
			}
		>
			<ChosenManyField
				choices={options
					.filter(({ value }) => chosen.includes(value))
					.map(({ value, label }) => ({ value, label }))}
				onRemove={(userId) => onChange(chosen.filter((id) => id !== userId))}
				removeLabel={({ label }) => m.form_remove({ name: label })}
				addButton={(more) => (
					<ManyChooser
						title={m.members_choose()}
						ask={m.members_find()}
						options={options}
						values={chosen}
						onApply={onChange}
						applyLabel={m.ui_apply()}
						trigger={
							<Button variant="quiet" className="h-7 px-2 phone:h-9">
								<IconPlus />
								{more > 0
									? m.ui_and_more({ count: more })
									: chosen.length > 0
										? m.members_person()
										: m.members_add_person()}
							</Button>
						}
					/>
				)}
			/>
		</FieldGroup>
	);
}
