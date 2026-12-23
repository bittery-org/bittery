import type { PrepareAccountKeyInput } from "@bittery/client-runtime/client";
import { errorText } from "@bittery/client-runtime/presentation";
import { useRuntimeClient } from "@bittery/client-runtime/react";
import {
	Button,
	copyWithToast,
	Dialog,
	DialogContent,
	DialogDescription,
	DialogFooter,
	DialogHeader,
	DialogTitle,
	DialogTrigger,
	Label,
	toast,
} from "@bittery/ui";
import {
	IconCopy as Copy,
	IconClipboardPaste as Download,
} from "@bittery/ui/icons";
import { type FormEvent, type ReactNode, useState } from "react";
import { AuthNotice } from "@/components/auth-notice";
import { SecretInput } from "@/components/secret-input";
import { useI18n } from "@/providers/i18n-provider";
import { useCredentialChange } from "./use-credential-change";

interface NewKeyTexts {
	trigger: string;
	title: string;
	description: string;
	warning?: string;
	passwordLabel: string;
	passwordPlaceholder: string;
	generate: string;
	displayTitle: string;
	displayDescription: string;
	displayKeyLabel: string;
	displayNotice?: ReactNode;
	copyLabel: string;
	acknowledgement: string;
	confirm: string;
	changed: string;
	refused: string;
	unknown: string;
	/** The way out of a dialog that nobody opened. */
	later?: string;
}

/**
 * Replaces the Secret Key or the Recovery Key. The person saves the new key before it counts, so no
 * outcome leaves them without the key that opens the Account.
 */
export function NewKeyDialog({
	accountId,
	kind,
	icon,
	texts,
	destructive = false,
	downloadKit,
	testId,
	onChanged,
	onClose,
}: {
	accountId: string;
	kind: PrepareAccountKeyInput["kind"];
	icon: ReactNode;
	texts: NewKeyTexts;
	destructive?: boolean;
	downloadKit: (key: string) => Promise<void>;
	testId: string;
	/** Runs if the Account is open with the new key. */
	onChanged?: () => void;
	/** Set, the dialog is open from the start and has no button of its own. */
	onClose?: () => void;
}) {
	const { m } = useI18n();
	const runtime = useRuntimeClient();
	const [open, setOpen] = useState(onClose !== undefined);
	const [currentPassword, setCurrentPassword] = useState("");
	const [isPreparing, setIsPreparing] = useState(false);
	const [newKey, setNewKey] = useState<string | null>(null);
	const [hasAcknowledged, setHasAcknowledged] = useState(false);
	const { change, isChanging, notice, clearNotice } = useCredentialChange(
		texts,
		onChanged,
	);

	const handleOpenChange = (nextOpen: boolean) => {
		if (isPreparing || isChanging) return;
		setOpen(nextOpen);
		setCurrentPassword("");
		setNewKey(null);
		setHasAcknowledged(false);
		clearNotice();
		if (nextOpen) return;
		void runtime.discardAccountSetup().catch(() => undefined);
		onClose?.();
	};

	const handleGenerate = async (event: FormEvent) => {
		event.preventDefault();
		setIsPreparing(true);
		try {
			setNewKey(
				await runtime.prepareAccountKey({
					accountId,
					currentMasterPassword: currentPassword,
					kind,
				}),
			);
		} catch (error) {
			toast.error(errorText(error, texts.refused));
		} finally {
			setIsPreparing(false);
		}
	};

	const handleConfirm = async () => {
		const isChanged = await change({
			accountId,
			currentMasterPassword: currentPassword,
			change: { type: kind },
		});
		if (isChanged) handleOpenChange(false);
	};

	return (
		<Dialog open={open} onOpenChange={handleOpenChange}>
			{!onClose && (
				<DialogTrigger asChild>
					<Button variant="outline">
						{icon}
						{texts.trigger}
					</Button>
				</DialogTrigger>
			)}
			<DialogContent className="sm:max-w-md" data-testid={testId}>
				{newKey === null ? (
					<form onSubmit={handleGenerate}>
						<DialogHeader>
							<DialogTitle>{texts.title}</DialogTitle>
							<DialogDescription>{texts.description}</DialogDescription>
						</DialogHeader>
						<div className="grid gap-4 py-4">
							{texts.warning && (
								<div className="rounded-lg border border-destructive/50 bg-destructive/10 p-3">
									<p className="text-destructive text-xs">
										<strong>{m.settings_common_warning()}</strong>{" "}
										{texts.warning}
									</p>
								</div>
							)}
							<div className="grid gap-2">
								<Label htmlFor="currentPassword">{texts.passwordLabel}</Label>
								<SecretInput
									id="currentPassword"
									className="h-8"
									value={currentPassword}
									onChange={(e) => setCurrentPassword(e.target.value)}
									placeholder={texts.passwordPlaceholder}
									autoFocus
									required
								/>
							</div>
						</div>
						<DialogFooter>
							<Button
								type="button"
								variant="outline"
								onClick={() => handleOpenChange(false)}
							>
								{texts.later ?? m.settings_common_action_cancel()}
							</Button>
							<Button
								type="submit"
								variant={destructive ? "destructive" : "default"}
								disabled={isPreparing}
							>
								{isPreparing
									? m.settings_recovery_key_common_action_verifying()
									: texts.generate}
							</Button>
						</DialogFooter>
					</form>
				) : (
					<>
						<DialogHeader>
							<DialogTitle>{texts.displayTitle}</DialogTitle>
							<DialogDescription>{texts.displayDescription}</DialogDescription>
						</DialogHeader>
						<div className="grid gap-4 py-4">
							<div className="relative rounded-xl border bg-muted/30 p-4">
								<div className="mb-2 font-medium text-muted-foreground text-xs uppercase tracking-wider">
									{texts.displayKeyLabel}
								</div>
								<div
									className="break-all font-mono text-sm tracking-wide"
									data-testid="new-key-value"
								>
									{newKey}
								</div>
							</div>

							<div className="grid grid-cols-2 gap-3">
								<Button
									type="button"
									variant="outline"
									onClick={() =>
										copyWithToast(newKey, texts.copyLabel, {
											showAutoClearMessage: false,
										})
									}
								>
									<Copy size={16} className="mr-2" />
									{m.settings_common_action_copy()}
								</Button>
								<Button
									type="button"
									variant="outline"
									onClick={() => downloadKit(newKey)}
								>
									<Download size={16} className="mr-2" />
									{m.settings_common_action_download_kit()}
								</Button>
							</div>

							{texts.displayNotice && (
								<div className="rounded-lg border border-amber-200 bg-amber-50 p-3 dark:border-amber-900 dark:bg-amber-950/30">
									<p className="text-amber-700 text-xs dark:text-amber-300">
										{texts.displayNotice}
									</p>
								</div>
							)}

							<label className="flex items-start gap-2">
								<input
									type="checkbox"
									checked={hasAcknowledged}
									onChange={(e) => setHasAcknowledged(e.target.checked)}
									className="mt-1"
								/>
								<span className="text-sm">{texts.acknowledgement}</span>
							</label>
							{notice && <AuthNotice>{notice}</AuthNotice>}
						</div>
						<DialogFooter>
							<Button
								type="button"
								variant="outline"
								onClick={() => handleOpenChange(false)}
							>
								{m.settings_common_action_cancel()}
							</Button>
							<Button
								type="button"
								onClick={handleConfirm}
								disabled={!hasAcknowledged || isChanging}
							>
								{isChanging ? m.settings_common_action_saving() : texts.confirm}
							</Button>
						</DialogFooter>
					</>
				)}
			</DialogContent>
		</Dialog>
	);
}
