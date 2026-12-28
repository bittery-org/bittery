import {
	errorText,
	type RuntimeVaultOption,
} from "@bittery/client-runtime/presentation";
import {
	useRuntimeClient,
	useRuntimeMutation,
} from "@bittery/client-runtime/react";
import { useI18n } from "@bittery/i18n/react";
import {
	Button,
	Dialog,
	IconButton,
	Menu,
	MenuContent,
	MenuItem,
	MenuSeparator,
	MenuTrigger,
	Problem,
	Question,
} from "@bittery/ui";
import {
	IconChevronRight,
	IconClock,
	IconDownload,
	IconEllipsis,
	IconLock,
	IconPencil,
	IconTrash,
	IconUserPlus,
	IconUsers,
} from "@bittery/ui/icons";
import { useState } from "react";
import { useToast } from "../frame/messages";
import { useDesktopServer } from "../platform";
import { useTeamPeople } from "../team/use-team";
import { DeleteVaultQuestion } from "./delete-vault-question";
import { DownloadVaultDialog } from "./download-vault-dialog";
import { EditVaultDialog } from "./edit-vault-dialog";
import { MembersDialog } from "./members-dialog";
import { peopleCount, seenBy } from "./people";
import { ShortForm } from "./short-form";
import { UnconfirmedKeyNotice } from "./unconfirmed-key-notice";
import { VaultKeyNotice } from "./vault-key-notice";
import { VaultSign } from "./vault-look";

type Layer = "edit" | "members" | "download" | "share" | "unshare" | "delete";

/** Which Vault this is, who sees it, and what can be done with it. */
export function VaultHead({
	vault,
	isClosed,
}: {
	vault: RuntimeVaultOption;
	/** This Device cannot open anything in it. */
	isClosed: boolean;
}) {
	const { m } = useI18n();
	const [layer, setLayer] = useState<Layer | null>(null);
	const isOwner = vault.role === "owner";
	const canManage = isOwner || vault.role === "admin";
	const isShared = vault.type === "team";
	const desktop = useDesktopServer();
	const teammates = useTeamPeople();
	const canShare = isOwner && !isShared && (!desktop || teammates.length > 0);
	const people = peopleCount(vault);
	const close = () => setLayer(null);
	const showMembers = () => setLayer("members");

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
						{vault.shortForm && (
							<ShortForm className="align-[0.125rem] text-small">
								{vault.shortForm}
							</ShortForm>
						)}
					</h1>
					{vault.isWaiting ? (
						<p
							data-testid="vault-status-pending"
							className="flex min-h-6 items-center gap-1.5 text-ink-quiet text-small phone:min-h-7 [&_.lucide]:size-3.5"
						>
							<IconClock />
							{m.vaults_detail_items_status_pending()}
						</p>
					) : (
						<button
							type="button"
							onClick={showMembers}
							className="finger -mb-0.5 flex min-h-6 max-w-full items-center gap-1 phone:-mb-1 phone:min-h-7 phone:gap-0.5 rounded-mark text-ink-quiet text-small transition-colors hover:text-ink [&_.lucide]:size-3.5"
						>
							<span className="truncate phone:hidden">{seenBy(vault)}</span>
							<span className="hidden truncate phone:block">
								{seenBy(vault, true)}
							</span>
							<IconChevronRight />
						</button>
					)}
				</div>
				<div className="-mr-inset flex gap-1.5 phone:mr-0">
					{canManage && (
						<Button onClick={() => setLayer("edit")} className="phone:hidden">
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
									onClick={() => setLayer("edit")}
									className="hidden phone:flex"
								>
									<IconPencil />
									{m.item_edit()}
								</MenuItem>
							)}
							<MenuItem
								onClick={showMembers}
								data-testid="vault-members-button"
							>
								<IconUsers />
								{m.members()}
							</MenuItem>
							{canShare && (
								<MenuItem
									onClick={() => setLayer("share")}
									data-testid="make-shared-button"
								>
									<IconUserPlus />
									{m.vault_share()}
								</MenuItem>
							)}
							{isOwner && isShared && people === 1 && (
								<MenuItem
									onClick={() => setLayer("unshare")}
									data-testid="make-private-button"
								>
									<IconLock />
									{m.vault_unshare()}
								</MenuItem>
							)}
							<MenuItem onClick={() => setLayer("download")}>
								<IconDownload />
								{m.vault_download()}
							</MenuItem>
							{isOwner && (
								<>
									<MenuSeparator />
									<MenuItem
										isDangerous
										onClick={() => setLayer("delete")}
										data-testid="delete-vault-button"
									>
										<IconTrash />
										{m.vault_delete()}
									</MenuItem>
								</>
							)}
						</MenuContent>
					</Menu>
				</div>
			</div>
			{vault.unconfirmedKeyId !== null && (
				<UnconfirmedKeyNotice vault={vault} keyId={vault.unconfirmedKeyId} />
			)}
			{vault.needsNewKey && (
				<VaultKeyNotice vault={vault} onLook={showMembers} />
			)}
			{isClosed && (
				<Problem
					sign={<IconLock />}
					title={m.vault_closed()}
					testId="vault-closed"
					actions={
						<Button size="big" onClick={showMembers}>
							<IconUsers />
							{m.members_look()}
						</Button>
					}
				>
					{m.vault_closed_text()}
				</Problem>
			)}
			<Dialog open={layer === "edit"} onOpenChange={(open) => !open && close()}>
				<EditVaultDialog vault={vault} onClose={close} />
			</Dialog>
			<Dialog
				open={layer === "members"}
				onOpenChange={(open) => !open && close()}
			>
				<MembersDialog
					vault={vault}
					onClose={close}
					onShare={canShare ? () => setLayer("share") : undefined}
				/>
			</Dialog>
			<Dialog
				open={layer === "download"}
				onOpenChange={(open) => !open && close()}
			>
				<DownloadVaultDialog vault={vault} onClose={close} />
			</Dialog>
			<ShareQuestions
				vault={vault}
				layer={layer}
				onClose={close}
				// Whoever opens a Vault for others wants to choose them next.
				onShared={() => setLayer("members")}
			/>
			<DeleteVaultQuestion
				vault={vault}
				isOpen={layer === "delete"}
				onClose={close}
			/>
		</>
	);
}

/** From a Vault of one's own to one that others can see, and back while nobody else is in it. */
function ShareQuestions({
	vault: { accountId, id: vaultId, name },
	layer,
	onClose,
	onShared,
}: {
	vault: RuntimeVaultOption;
	layer: Layer | null;
	onClose: () => void;
	onShared: () => void;
}) {
	const { m } = useI18n();
	const toast = useToast();
	const runtime = useRuntimeClient();
	const convert = useRuntimeMutation({
		accountId: () => accountId,
		mutationFn: (vaultType: "shared" | "personal", signal) =>
			runtime.convertVaultType({ accountId, vaultId, vaultType }, { signal }),
	});
	const run = async (vaultType: "shared" | "personal") => {
		try {
			await convert.mutateAsync(vaultType);
			if (vaultType === "shared") return onShared();
			onClose();
			toast(m.vault_unshared({ vault: name }));
		} catch (error) {
			toast.error(errorText(error, m.vault_share_failed()));
		}
	};
	const shared = {
		onOpenChange: (open: boolean) => !open && onClose(),
		cancelLabel: m.cancel(),
		staysOpen: true,
		busy: convert.isPending && m.form_saving(),
	};
	return (
		<>
			<Question
				{...shared}
				open={layer === "share"}
				testId="make-shared-dialog"
				title={m.vault_share_title({ vault: name })}
				description={m.vault_share_text()}
				confirmLabel={m.vault_share()}
				confirmTestId="make-shared-confirm-button"
				onConfirm={() => void run("shared")}
			/>
			<Question
				{...shared}
				open={layer === "unshare"}
				testId="make-private-dialog"
				title={m.vault_unshare_title({ vault: name })}
				description={m.vault_unshare_text()}
				confirmLabel={m.vault_unshare()}
				confirmTestId="make-private-confirm-button"
				onConfirm={() => void run("personal")}
			/>
		</>
	);
}
