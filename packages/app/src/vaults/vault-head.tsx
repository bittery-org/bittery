import {
	errorText,
	type RuntimeVaultOption,
} from "@bittery/client-runtime/presentation";
import {
	useRuntimeAccountIdentity,
	useRuntimeClient,
	useRuntimeMutation,
} from "@bittery/client-runtime/react";
import { getLocale } from "@bittery/i18n/paraglide/runtime";
import { useI18n } from "@bittery/i18n/react";
import {
	Button,
	Dialog,
	DialogContent,
	DialogDescription,
	DialogHeader,
	DialogTitle,
	IconButton,
	LoadingRows,
	Menu,
	MenuContent,
	MenuItem,
	MenuSeparator,
	MenuTrigger,
	Question,
	toast,
} from "@bittery/ui";
import {
	IconChevronRight,
	IconEllipsis,
	IconLock,
	IconPencil,
	IconTrash,
	IconUsers,
} from "@bittery/ui/icons";
import { useQuery } from "@tanstack/react-query";
import { useNavigate } from "@tanstack/react-router";
import { useState } from "react";
import { AddMemberDialog } from "./add-member-dialog";
import { DeleteVaultDialog } from "./delete-vault-dialog";
import { EditVaultDialog, type UpdateVaultData } from "./edit-vault-dialog";
import { UnconfirmedKeyNotice } from "./unconfirmed-key-notice";
import { VaultKeyNotice } from "./vault-key-notice";
import { VaultSign } from "./vault-look";
import { VaultMemberList } from "./vault-member-list";

type OpenDialog = "edit" | "delete" | "members" | "share" | "unshare" | null;

/** Which Vault this is, who sees it, and what can be done with it. */
export function VaultHead({ vault }: { vault: RuntimeVaultOption }) {
	const { m } = useI18n();
	const [dialog, setDialog] = useState<OpenDialog>(null);
	const members = useVaultMembers(vault);
	const isOwner = vault.role === "owner";
	const canManage = isOwner || vault.role === "admin";
	const isShared = vault.type === "team";
	const memberCount = members.data?.length ?? 0;

	// Somebody may have left since the last answer, so the dialog always asks again.
	const showMembers = () => {
		setDialog("members");
		void members.refetch();
	};
	const showWhile = (name: OpenDialog) => ({
		open: dialog === name,
		onOpenChange: (open: boolean) => setDialog(open ? name : null),
	});

	return (
		<>
			<div
				data-moves
				data-testid="vault-detail-list"
				data-vault-id={vault.id}
				className="steps-back mt-2 mb-3.5 flex items-center gap-3.5 px-inset text-ink phone:mt-3.5 phone:mb-1.5 phone:pr-0"
			>
				<VaultSign vault={vault} look="tile" />
				<div className="min-w-0 flex-1">
					<h1 className="truncate font-semibold text-title leading-[1.3] tracking-title">
						{vault.name}
					</h1>
					<button
						type="button"
						onClick={showMembers}
						className="-mb-0.5 flex min-h-6 max-w-full phone:min-h-7 items-center gap-1 rounded-mark text-ink-quiet text-small transition-colors hover:text-ink [&_.lucide]:size-3.5"
					>
						<span className="truncate">
							<SeenBy vault={vault} members={members.data} />
						</span>
						<IconChevronRight />
					</button>
				</div>
				<div className="-mr-inset flex gap-1.5 phone:mr-0">
					{canManage && (
						<Button onClick={() => setDialog("edit")} className="phone:hidden">
							<IconPencil />
							{m.item_edit()}
						</Button>
					)}
					<Menu>
						<MenuTrigger
							render={
								<IconButton
									label={m.vault_more()}
									data-testid="vault-menu-button"
									className="phone:size-11"
								>
									<IconEllipsis />
								</IconButton>
							}
						/>
						<MenuContent>
							{canManage && (
								<MenuItem
									onClick={() => setDialog("edit")}
									className="hidden phone:flex"
								>
									<IconPencil />
									{m.item_edit()}
								</MenuItem>
							)}
							<MenuItem onClick={showMembers}>
								<IconUsers />
								{m.vaults_detail_tab_members()}
							</MenuItem>
							{isOwner && !isShared && (
								<MenuItem
									onClick={() => setDialog("share")}
									data-testid="make-shared-button"
								>
									<IconUsers />
									{m.vaults_detail_convert_action_make_shared()}
								</MenuItem>
							)}
							{isOwner && isShared && (
								<MenuItem
									className="h-auto min-h-8 py-1.5 phone:min-h-12"
									disabled={memberCount !== 1}
									onClick={() => setDialog("unshare")}
									data-testid={
										memberCount === 1
											? "make-private-button"
											: "make-private-button-disabled"
									}
								>
									<IconLock />
									<span className="grid leading-4.5">
										{m.vaults_detail_convert_action_make_private()}
										{memberCount > 1 && (
											<small className="text-ink-soft text-tiny">
												{m.vaults_detail_convert_make_private_disabled_reason({
													count: memberCount,
												})}
											</small>
										)}
									</span>
								</MenuItem>
							)}
							{isOwner && (
								<>
									<MenuSeparator />
									<MenuItem isDangerous onClick={() => setDialog("delete")}>
										<IconTrash />
										{m.vaults_page_card_action_delete_vault()}
									</MenuItem>
								</>
							)}
						</MenuContent>
					</Menu>
				</div>
			</div>
			{vault.unconfirmedKeyId !== null && (
				<UnconfirmedKeyNotice
					accountId={vault.accountId}
					vaultId={vault.id}
					keyId={vault.unconfirmedKeyId}
				/>
			)}
			{vault.needsNewKey && (
				<VaultKeyNotice vaultId={vault.id} members={members.data ?? []} />
			)}
			<VaultDialogs vault={vault} showWhile={showWhile} />
			<Dialog {...showWhile("members")}>
				<DialogContent className="w-[min(41rem,100%-2rem)]">
					<DialogHeader>
						<DialogTitle>{m.vaults_nav_members_dialog_title()}</DialogTitle>
						<DialogDescription>
							{canManage
								? m.vaults_detail_members_description_can_manage()
								: m.vaults_detail_members_description_read_only()}
						</DialogDescription>
					</DialogHeader>
					{canManage && isShared && <AddMemberDialog vaultId={vault.id} />}
					{members.isLoading ? (
						<LoadingRows label={m.vaults_nav_members_dialog_title()} />
					) : members.isError && !members.data ? (
						<p role="alert" className="text-ink-soft">
							{errorText(members.error)}
						</p>
					) : (
						<VaultMemberList
							vaultId={vault.id}
							members={[...(members.data ?? [])]}
							userRole={vault.role}
						/>
					)}
					{!isShared && (
						<p className="flex items-center gap-3 text-ink-soft">
							<IconLock />
							{m.vaults_detail_members_personal_hint()}
						</p>
					)}
				</DialogContent>
			</Dialog>
		</>
	);
}

/** Only the Server knows them, so they are missing without a connection. */
function useVaultMembers(vault: RuntimeVaultOption) {
	const runtime = useRuntimeClient();
	return useQuery({
		queryKey: ["runtime", "vaultMembers", vault.accountId, vault.id],
		queryFn: ({ signal }) =>
			runtime.listVaultMembers(
				{ accountId: vault.accountId, vaultId: vault.id },
				{ signal },
			),
	});
}

const SHOWN_NAMES = 4;

/** "Visible to you, Jonas and Mila". */
function SeenBy({
	vault,
	members,
}: {
	vault: RuntimeVaultOption;
	members: readonly { name: string; email: string }[] | undefined;
}) {
	const { m } = useI18n();
	const me = useRuntimeAccountIdentity();
	if (vault.type === "personal") return m.vault_seen_by_you();
	if (!members) return m.vault_shared();
	if (members.length === 1) return m.vault_seen_by_you();
	const others = members
		.filter(({ email }) => email !== me?.email)
		.map(({ name }) => name.split(" ")[0] ?? name);
	const names = [m.you(), ...others];
	const isAll = names.length <= SHOWN_NAMES + 1;
	const shown = isAll
		? names
		: [
				...names.slice(0, SHOWN_NAMES),
				m.more_people({ count: names.length - SHOWN_NAMES }),
			];
	return m.vault_seen_by({
		people: new Intl.ListFormat(getLocale(), { type: "conjunction" }).format(
			shown,
		),
	});
}

function VaultDialogs({
	vault,
	showWhile,
}: {
	vault: RuntimeVaultOption;
	showWhile: (name: OpenDialog) => {
		open: boolean;
		onOpenChange: (open: boolean) => void;
	};
}) {
	const { m } = useI18n();
	const runtime = useRuntimeClient();
	const navigate = useNavigate();
	const { accountId, id: vaultId } = vault;
	const convert = useRuntimeMutation({
		accountId: () => accountId,
		mutationFn: (vaultType: "shared" | "personal", signal) =>
			runtime.convertVaultType({ accountId, vaultId, vaultType }, { signal }),
	});

	const update = async (_: string, data: UpdateVaultData) => {
		// The picture needs the Server and may be refused. It goes first, so a refusal leaves the
		// whole Vault as it was; name and icon are durable work and may wait for a connection.
		if (data.imageFile || data.removeImage)
			await runtime.setVaultImage({
				accountId,
				vaultId,
				file: data.imageFile ?? null,
			});
		const name = data.name.trim() === vault.name ? null : data.name;
		const icon = data.icon && data.icon !== vault.icon ? data.icon : null;
		if (name !== null || icon !== null)
			await runtime.updateVault({
				accountId,
				vaultId,
				name,
				icon: icon ? { type: "set", value: icon } : { type: "unchanged" },
			});
	};
	const remove = async () => {
		await runtime.deleteVault({ vaultId, accountId });
		await navigate({ to: "/vaults" });
		toast(m.vaults_detail_toast_vault_deleted());
	};
	const convertTo = async (vaultType: "shared" | "personal") => {
		try {
			await convert.mutateAsync(vaultType);
			toast(
				vaultType === "shared"
					? m.vaults_detail_toast_convert_to_shared_success()
					: m.vaults_detail_toast_convert_to_private_success(),
			);
		} catch (error) {
			toast.error(errorText(error, m.vaults_detail_toast_convert_failed()));
		}
	};

	return (
		<>
			<EditVaultDialog {...showWhile("edit")} vault={vault} onSubmit={update} />
			<DeleteVaultDialog
				{...showWhile("delete")}
				vault={vault}
				onConfirm={remove}
			/>
			<Question
				{...showWhile("share")}
				testId="make-shared-dialog"
				title={m.vaults_detail_convert_confirm_make_shared_title()}
				description={m.vaults_detail_convert_confirm_make_shared_description()}
				cancelLabel={m.cancel()}
				confirmLabel={m.vaults_detail_convert_confirm_make_shared_action_confirm()}
				confirmTestId="make-shared-confirm-button"
				onConfirm={() => void convertTo("shared")}
			/>
			<Question
				{...showWhile("unshare")}
				testId="make-private-dialog"
				title={m.vaults_detail_convert_confirm_make_private_title()}
				description={m.vaults_detail_convert_confirm_make_private_description()}
				cancelLabel={m.cancel()}
				confirmLabel={m.vaults_detail_convert_confirm_make_private_action_confirm()}
				confirmTestId="make-private-confirm-button"
				onConfirm={() => void convertTo("personal")}
			/>
		</>
	);
}
