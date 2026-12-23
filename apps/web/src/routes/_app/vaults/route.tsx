import {
	findRuntimeVault,
	isConnectionRequired,
	vaultNavEntries,
} from "@bittery/client-runtime/presentation";
import {
	useCreateVault,
	useRuntimeClient,
	useRuntimeItemsView,
	useRuntimeSession,
} from "@bittery/client-runtime/react";
import { useAvailableTags, useItemCounts } from "@bittery/core/hooks";
import {
	Button,
	CreateVaultDialog,
	type CreateVaultFormValue,
	DeleteVaultDialog,
	EditVaultDialog,
	Sheet,
	SheetContent,
	toast,
	type UpdateVaultData,
} from "@bittery/ui";
import { IconVault as VaultIcon } from "@bittery/ui/icons";
import {
	createFileRoute,
	Outlet,
	useNavigate,
	useParams,
} from "@tanstack/react-router";
import { useState } from "react";
import { VaultNavSidebar } from "@/components/vault/vault-nav-sidebar";
import { finishVaultCreation } from "@/lib/vault-creation";
import { useI18n } from "@/providers/i18n-provider";
import { VaultDndProvider } from "@/providers/vault-dnd-provider";

export const Route = createFileRoute("/_app/vaults")({
	component: VaultsLayout,
});

function VaultsLayout() {
	const { m } = useI18n();
	const navigate = useNavigate();
	const params = useParams({ strict: false });
	const currentVaultId = (params as { vaultId?: string }).vaultId;

	// One projection feeds the whole sidebar: the Vaults it lists, the tags it groups by
	// and the counts beside them. Before this the Vault rows came from the transitional
	// Vault keys, which a Runtime Sign-in never fills, so the sidebar was empty.
	const { items, vaults, state: itemsState } = useRuntimeItemsView();
	const sidebarVaults = vaultNavEntries(vaults);
	const availableTags = useAvailableTags(items);
	// A count of nothing is not a count of zero: only a ready projection may claim one.
	const itemCounts = useItemCounts(itemsState === "ready" ? items : undefined);
	const createVault = useCreateVault();
	const runtime = useRuntimeClient();
	const session = useRuntimeSession();
	const accounts = session.accounts.flatMap((account) =>
		account.access === "unlocked" && account.displayIdentity
			? [{ accountId: account.accountId, email: account.displayIdentity.email }]
			: [],
	);

	const [isSidebarOpen, setIsSidebarOpen] = useState(false);
	const [isCreateVaultDialogOpen, setIsCreateVaultDialogOpen] = useState(false);
	const [isEditVaultDialogOpen, setIsEditVaultDialogOpen] = useState(false);
	const [editingVault, setEditingVault] = useState<{
		id: string;
		name: string;
		icon?: string | null;
		imageUrl?: string | null;
	} | null>(null);
	const [isDeleteVaultDialogOpen, setIsDeleteVaultDialogOpen] = useState(false);
	const [deletingVault, setDeletingVault] = useState<{
		id: string;
		name: string;
	} | null>(null);

	const handleCreateVault = async (data: CreateVaultFormValue) => {
		const { accountId } = data;
		const vault = await createVault.mutateAsync({
			accountId,
			name: data.name,
			vaultType: data.type === "team" ? "shared" : "personal",
			icon: data.icon,
		});
		navigate({ to: "/vaults/$vaultId", params: { vaultId: vault.vaultId } });
		void finishVaultCreation(
			runtime,
			{ accountId, ...vault },
			data.imageFile,
		).then((result) => {
			if (result === "rejected")
				toast.error(m.vaults_create_dialog_toast_create_failed());
			if (result === "withoutPicture")
				toast.error(m.vaults_create_dialog_toast_image_failed());
		});
	};

	const handleOpenEditVault = (vault: {
		id: string;
		name: string;
		icon?: string | null;
		imageUrl?: string | null;
	}) => {
		setEditingVault(vault);
		setIsEditVaultDialogOpen(true);
	};

	const handleUpdateVault = async (vaultId: string, data: UpdateVaultData) => {
		const vault = findRuntimeVault(vaults, vaultId);
		if (!vault) throw new Error();
		const { accountId } = vault;
		// The picture needs the Server and may be refused. It goes first, so a refusal leaves the
		// whole Vault as it was; name and icon are durable work and may wait for a connection.
		if (data.imageFile || data.removeImage) {
			try {
				await runtime.setVaultImage({
					accountId,
					vaultId,
					file: data.imageFile ?? null,
				});
			} catch (error) {
				throw new Error(
					isConnectionRequired(error)
						? m.server_command_offline()
						: m.vaults_edit_dialog_toast_image_failed(),
				);
			}
		}
		const name = data.name.trim() === vault.name ? null : data.name;
		const icon = data.icon && data.icon !== vault.icon ? data.icon : null;
		if (name !== null || icon !== null) {
			try {
				await runtime.updateVault({
					accountId,
					vaultId,
					name,
					icon: icon ? { type: "set", value: icon } : { type: "unchanged" },
				});
			} catch {
				throw new Error(m.vaults_edit_dialog_toast_update_failed());
			}
		}
		setEditingVault(null);
	};

	const handleOpenDeleteVault = (vault: { id: string; name: string }) => {
		setDeletingVault(vault);
		setIsDeleteVaultDialogOpen(true);
	};

	const handleDeleteVault = async (vaultId: string) => {
		const accountId = findRuntimeVault(vaults, vaultId)?.accountId;
		if (!accountId) throw new Error();
		try {
			await runtime.deleteVault({ vaultId, accountId });
		} catch {
			throw new Error(m.vaults_delete_dialog_toast_delete_failed());
		}
		setDeletingVault(null);
		if (currentVaultId === vaultId) {
			navigate({ to: "/vaults" });
		}
		toast.success(m.vaults_detail_toast_vault_deleted());
	};

	const tags = availableTags;

	return (
		<VaultDndProvider>
			<div className="flex min-h-0 flex-1 overflow-hidden">
				{/* Desktop sidebar */}
				<aside className="hidden w-54 shrink-0 flex-col border-r lg:flex">
					<VaultNavSidebar
						hasHeaderInset
						vaults={sidebarVaults}
						tags={tags}
						itemCounts={itemCounts}
						currentVaultId={currentVaultId}
						onNewVault={() => setIsCreateVaultDialogOpen(true)}
						onEditVault={handleOpenEditVault}
						onDeleteVault={handleOpenDeleteVault}
					/>
				</aside>

				{/* Main content area */}
				<div className="flex min-h-0 min-w-0 flex-1 flex-col overflow-hidden">
					{/* Mobile header with sidebar toggle */}
					<div className="flex h-10 shrink-0 items-center border-b pr-3 pl-12 lg:hidden">
						<Button
							variant="ghost"
							size="sm"
							className="h-8 w-8 p-0"
							onClick={() => setIsSidebarOpen(true)}
							aria-label={m.vaults_nav_sidebar_toggle()}
						>
							<VaultIcon className="h-4 w-4" />
						</Button>
					</div>

					{/* Child routes render here */}
					<div className="flex min-h-0 flex-1 overflow-hidden">
						<Outlet />
					</div>
				</div>

				{/* Mobile sidebar Sheet */}
				<Sheet open={isSidebarOpen} onOpenChange={setIsSidebarOpen}>
					<SheetContent side="left" className="w-64 p-0">
						<VaultNavSidebar
							vaults={sidebarVaults}
							tags={tags}
							itemCounts={itemCounts}
							currentVaultId={currentVaultId}
							onNewVault={() => {
								setIsSidebarOpen(false);
								setIsCreateVaultDialogOpen(true);
							}}
							onEditVault={(vault) => {
								setIsSidebarOpen(false);
								handleOpenEditVault(vault);
							}}
							onDeleteVault={(vault) => {
								setIsSidebarOpen(false);
								handleOpenDeleteVault(vault);
							}}
							onNavigate={() => setIsSidebarOpen(false)}
						/>
					</SheetContent>
				</Sheet>

				{/* Vault Dialogs */}
				<CreateVaultDialog
					open={isCreateVaultDialogOpen}
					onOpenChange={setIsCreateVaultDialogOpen}
					onSubmit={handleCreateVault}
					accounts={accounts}
					defaultAccountId={session.accountId ?? ""}
				/>

				<EditVaultDialog
					key={editingVault?.id || "edit-vault-dialog"}
					open={isEditVaultDialogOpen}
					onOpenChange={(open) => {
						setIsEditVaultDialogOpen(open);
						if (!open) setEditingVault(null);
					}}
					vault={editingVault}
					onSubmit={handleUpdateVault}
				/>

				<DeleteVaultDialog
					open={isDeleteVaultDialogOpen}
					onOpenChange={(open) => {
						setIsDeleteVaultDialogOpen(open);
						if (!open) setDeletingVault(null);
					}}
					vault={deletingVault}
					onConfirm={handleDeleteVault}
				/>
			</div>
		</VaultDndProvider>
	);
}
