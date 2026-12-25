import {
	errorText,
	mayHaveBeenApplied,
	type RuntimeVaultOption,
} from "@bittery/client-runtime/presentation";
import {
	useRuntimeAccountIdentity,
	useRuntimeClient,
} from "@bittery/client-runtime/react";
import { getLocale } from "@bittery/i18n/paraglide/runtime";
import { useI18n } from "@bittery/i18n/react";
import { Button, Problem, toast } from "@bittery/ui";
import { IconRefresh, IconTrash, IconTriangleAlert } from "@bittery/ui/icons";
import { useQueryClient } from "@tanstack/react-query";
import { useNavigate } from "@tanstack/react-router";
import { useState } from "react";
import {
	type AccountLeftovers,
	leftoverLabel,
	removeAccountFromDevice,
} from "../account/account-removal";
import { useItems } from "../items/items-provider";
import { useAttempt } from "../outside/use-attempt";
import { MasterPasswordField } from "./master-password-field";
import {
	SettingEnd,
	SettingForm,
	SettingRow,
	SettingText,
} from "./setting-row";
import { useSettings } from "./settings-context";
import { isWrongPassword } from "./use-credentials";

/**
 * Core deletes the Account at the Server and then on this Device. If something is left here, the card says
 * what, and repeats only that part. Closing it leads out of the app, and the next start removes the rest.
 */
export function DeleteSetting() {
	const { m } = useI18n();
	const queryClient = useQueryClient();
	const navigate = useNavigate();
	const [leftovers, setLeftovers] = useState<AccountLeftovers | null>(null);
	const settle = async (left: AccountLeftovers | null) => {
		setLeftovers(left);
		if (left !== null) return;
		// The cache holds opened Items of an Account that no longer exists.
		queryClient.clear();
		// It is about no Account any more, and names none.
		toast(m.account_deleted());
		await navigate({ to: "/" });
	};
	return (
		<SettingRow
			id="delete"
			sign={<IconTrash />}
			name={m.account_delete()}
			state={m.account_delete_what()}
			isDangerous
		>
			{leftovers ? (
				<Leftovers leftovers={leftovers} onSettled={settle} />
			) : (
				<DeleteForm onSettled={settle} />
			)}
		</SettingRow>
	);
}

type Settle = (leftovers: AccountLeftovers | null) => Promise<void>;

const isMine = ({ members }: RuntimeVaultOption) => members.length <= 1;

function DeleteForm({ onSettled }: { onSettled: Settle }) {
	const { m } = useI18n();
	const runtime = useRuntimeClient();
	const me = useRuntimeAccountIdentity();
	const { accountId, items, trashedItems, unreadable, sortedVaults } =
		useItems();
	const { close, open } = useSettings();
	const [masterPassword, setMasterPassword] = useState("");
	const [error, setError] = useState<string>();
	const deleting = useAttempt();

	const mine = sortedVaults.filter(isMine);
	const isGoing = ({ vaultId }: { vaultId: string }) =>
		mine.some(({ id }) => id === vaultId);
	const trashed = trashedItems.filter(isGoing).length;
	// Also what does not open here.
	const count = [...items, ...unreadable].filter(isGoing).length + trashed;
	const names = new Intl.ListFormat(getLocale(), { type: "conjunction" });
	const vaults = names.format(
		mine.length > 3
			? [
					...mine.slice(0, 2).map(({ name }) => name),
					m.vaults_more_count({ count: mine.length - 2 }),
				]
			: mine.map(({ name }) => name),
	);

	const fail = (text: string) => {
		setError(text);
		document.getElementById("delete-password")?.focus();
	};
	const deleteAccount = () =>
		deleting.run(async () => {
			if (masterPassword === "") return fail(m.master_password_missing());
			if (accountId === null || !me) return;
			try {
				const outcome = await runtime.deleteAccount({
					accountId,
					masterPassword,
					confirmEmail: me.email,
				});
				if (outcome.type === "blocked") return fail(m.account_delete_blocked());
				if (outcome.type !== "deleted")
					return fail(m.account_delete_other_email());
				const areas = outcome.failures ?? [];
				if (areas.length === 0) runtime.selectAccount(null);
				await onSettled(areas.length === 0 ? null : { accountId, areas });
			} catch (cause) {
				fail(
					mayHaveBeenApplied(cause)
						? m.account_delete_unknown()
						: isWrongPassword(cause)
							? m.error_master_password_wrong()
							: errorText(cause, m.account_not_deleted()),
				);
			}
		});
	return (
		<SettingForm onSubmit={deleteAccount} data-testid="delete-account-form">
			<SettingText>
				{mine.length > 0 && (
					<b>
						{count === 1
							? m.account_delete_items_one({ vaults })
							: m.account_delete_items({ count, vaults })}
					</b>
				)}{" "}
				{trashed > 0 && `${m.account_delete_trash()} `}
				{mine.length < sortedVaults.length && `${m.account_delete_shared()} `}
				{m.account_delete_final()}
			</SettingText>
			<MasterPasswordField
				id="delete-password"
				isFirst
				value={masterPassword}
				onChange={(next) => {
					setError(undefined);
					setMasterPassword(next);
				}}
				error={error}
			/>
			<SettingEnd>
				<Button
					variant="quiet"
					onClick={() => open("export")}
					disabled={deleting.isRunning}
					className="-ml-3 mr-auto"
				>
					{m.account_export_first()}
				</Button>
				<Button onClick={close} disabled={deleting.isRunning}>
					{m.cancel()}
				</Button>
				<Button
					type="submit"
					variant="danger"
					className="phone:flex-[1.6]"
					busy={deleting.isRunning && m.account_delete_busy()}
					data-testid="delete-account-confirm"
				>
					{m.account_delete()}
				</Button>
			</SettingEnd>
		</SettingForm>
	);
}

function Leftovers({
	leftovers: { accountId, areas },
	onSettled,
}: {
	leftovers: AccountLeftovers;
	onSettled: Settle;
}) {
	const { m } = useI18n();
	const runtime = useRuntimeClient();
	const removing = useAttempt();
	return (
		<div className="pb-1">
			<Problem
				sign={<IconTriangleAlert />}
				title={m.account_left_title()}
				testId="delete-account-incomplete"
				actions={
					<Button
						data-first-focus
						busy={removing.isRunning && m.account_delete_busy()}
						onClick={() =>
							removing.run(async () =>
								onSettled(await removeAccountFromDevice(runtime, accountId)),
							)
						}
					>
						<IconRefresh />
						{m.outside_silent_retry()}
					</Button>
				}
			>
				<p>{m.account_left_text()}</p>
				<ul
					className="mt-1 list-disc pl-5"
					data-testid="delete-account-incomplete-areas"
				>
					{areas.map((area) => (
						<li key={area}>{leftoverLabel(area, m)}</li>
					))}
				</ul>
			</Problem>
		</div>
	);
}
