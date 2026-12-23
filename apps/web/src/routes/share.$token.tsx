import { isApiErrorStatus } from "@bittery/api-contract";
import { errorText } from "@bittery/client-runtime/presentation";
import { usePlatformCrypto } from "@bittery/core/hooks";
import { readShareKeyFromUrl } from "@bittery/core/services/share-url";
import { formatDate, formatDateTime } from "@bittery/i18n/format/browser";
import { m as messages } from "@bittery/i18n/paraglide/messages";
import { useApiClient } from "@bittery/shared/api";
import { apiQueries } from "@bittery/shared/api-query";
import { base64ToArrayBuffer } from "@bittery/shared/crypto";
import type { SharedItemPayload } from "@bittery/shared/types";
import {
	Button,
	Card,
	CardContent,
	CardDescription,
	CardFooter,
	CardHeader,
	CardTitle,
	cn,
	copyWithToast,
	Input,
	Label,
	toast,
} from "@bittery/ui";
import {
	IconCircleAlert as AlertCircle,
	IconCalendar as Calendar,
	IconCheck as Check,
	IconClock as Clock,
	IconCopy as Copy,
	IconExternalLink as ExternalLink,
	IconEye as Eye,
	IconEyeOff as EyeOff,
	IconLoaderCircle as Loader2,
	IconLock as Lock,
	IconMail as Mail,
	IconShieldCheck as ShieldCheck,
	IconTriangleAlert as TriangleAlert,
	IconX as X,
} from "@bittery/ui/icons";
import { useMutation, useQuery } from "@tanstack/react-query";
import { createFileRoute, Link } from "@tanstack/react-router";
import { useId, useState } from "react";
import {
	isOneTimeShareLink,
	resolveShareAccessStage,
	type ShareLinkInfoStatus,
} from "@/lib/share-access-gate";
import { useI18n } from "@/providers/i18n-provider";

export const Route = createFileRoute("/share/$token")({
	component: ShareAccessPage,
	head: () => ({
		meta: [{ title: messages.share_access_meta_title() }],
	}),
});

const categoryTitles = {
	login: messages.vaults_detail_items_category_login_title,
	"secure-note": messages.vaults_detail_items_category_secure_note_title,
	"credit-card": messages.vaults_detail_items_category_credit_card_title,
	identity: messages.vaults_detail_items_category_identity_title,
	totp: messages.vaults_detail_items_category_totp_title,
};

function ShareAccessPage() {
	const { token } = Route.useParams();
	const api = useApiClient();
	const crypto = usePlatformCrypto();
	const { m } = useI18n();

	const [email, setEmail] = useState("");
	const [verificationCode, setVerificationCode] = useState("");
	const [emailSent, setEmailSent] = useState(false);
	const [decryptedItem, setDecryptedItem] = useState<SharedItemPayload | null>(
		null,
	);
	const [decryptionFailed, setDecryptionFailed] = useState(false);

	const [shareKey] = useState<string | null>(() =>
		readShareKeyFromUrl(window.location.href),
	);

	// Get share link info
	const linkInfoQuery = useQuery({
		...apiQueries.shares.public(api, token),
		meta: { showsOwnError: true },
	});
	// For a recipient, a refusal is about the address or the code and never about a role.
	const accessError = (error: Error) =>
		isApiErrorStatus(error, 400) || isApiErrorStatus(error, 403)
			? m.share_access_error_refused()
			: errorText(error);

	// Request email verification
	const requestVerificationMutation = useMutation({
		mutationFn: () =>
			api.share.verifyEmail(token, { email }).then((r) => r.data),
		onSuccess: () => {
			setEmailSent(true);
			toast.success(m.share_access_email_toast_code_sent());
		},
		onError: (error: Error) => toast.error(accessError(error)),
	});

	// Verify email and access
	const verifyAndAccessMutation = useMutation({
		mutationFn: () =>
			api.share
				.emailAccess(token, {
					email,
					code: verificationCode,
				})
				.then((r) => r.data),
		onSuccess: async (data) => {
			await showItem(data);
		},
		onError: (error: Error) => toast.error(accessError(error)),
	});

	async function showItem(data: Parameters<typeof decryptSharedItem>[0]) {
		try {
			setDecryptedItem(await decryptSharedItem(data));
			setDecryptionFailed(false);
		} catch (error) {
			console.error("Decryption error:", error);
			setDecryptionFailed(true);
		}
	}

	async function decryptSharedItem(data: {
		encryptedItemData: string;
		encryptionIv: string;
		encryptedShareKey: string;
		shareKeyIv: string;
	}) {
		if (!shareKey) {
			throw new Error("The share link has no key");
		}

		const shareKeyRef = await crypto.importKey(base64ToArrayBuffer(shareKey));
		try {
			const decrypted = await crypto.decrypt(
				{
					ciphertext: data.encryptedItemData,
					iv: data.encryptionIv,
					algorithm: "AES-GCM-AAD-V1",
				},
				shareKeyRef,
				null,
			);
			return JSON.parse(decrypted) as SharedItemPayload;
		} finally {
			await crypto.destroyKey(shareKeyRef);
		}
	}
	// Consuming the link is a deliberate user action, never a side effect of
	// navigation: `share.accessPublic` increments `access_count` server-side, so
	// firing it on mount would let a plain refresh burn a one-time link.
	const revealMutation = useMutation({
		mutationFn: async () => showItem((await api.share.access(token)).data),
		onError: (error: Error) => {
			toast.error(errorText(error));
			// The link may be used up although the answer got lost.
			void linkInfoQuery.refetch();
		},
	});

	const linkInfo = linkInfoQuery.data;
	const linkInfoStatus: ShareLinkInfoStatus = linkInfoQuery.isLoading
		? "loading"
		: linkInfoQuery.error
			? "error"
			: "ready";
	const stage = resolveShareAccessStage({
		linkInfoStatus,
		linkInfo,
		hasShareKey: !!shareKey,
		revealPending: revealMutation.isPending,
		hasDecryptedItem: !!decryptedItem,
		hasFailure: decryptionFailed,
	});
	const isOneTimeUse = isOneTimeShareLink(linkInfo);
	const expiresAt =
		linkInfo && "expiresAt" in linkInfo ? linkInfo.expiresAt : null;

	// Loading state
	if (stage === "loading") {
		return (
			<div className="flex min-h-screen w-full items-center justify-center bg-muted/30 p-4">
				<Card className="w-full max-w-md">
					<CardContent className="flex flex-col items-center justify-center py-12">
						<Loader2 className="h-8 w-8 animate-spin text-primary" />
						<p className="mt-4 text-muted-foreground">
							{m.share_access_loading()}
						</p>
					</CardContent>
				</Card>
			</div>
		);
	}

	// Error state
	if (stage === "link-not-found" || !linkInfo) {
		const isMissing =
			!linkInfoQuery.error || isApiErrorStatus(linkInfoQuery.error, 404);
		return (
			<div className="flex min-h-screen w-full items-center justify-center bg-muted/30 p-4">
				<Card className="w-full max-w-md">
					<CardHeader className="text-center">
						<div className="mx-auto mb-4 flex h-12 w-12 items-center justify-center rounded-full bg-destructive/10">
							<AlertCircle className="h-6 w-6 text-destructive" />
						</div>
						<CardTitle>
							{isMissing
								? m.share_access_not_found_title()
								: m.server_read_failed_title()}
						</CardTitle>
						<CardDescription role="alert">
							{isMissing
								? m.share_access_not_found_description()
								: errorText(linkInfoQuery.error)}
						</CardDescription>
					</CardHeader>
					<CardFooter className="justify-center">
						{isMissing ? (
							<Link to="/">
								<Button variant="outline">
									{m.share_access_action_home()}
								</Button>
							</Link>
						) : (
							<Button
								variant="outline"
								onClick={() => void linkInfoQuery.refetch()}
							>
								{m.server_read_retry()}
							</Button>
						)}
					</CardFooter>
				</Card>
			</div>
		);
	}

	// Link not valid
	if (stage === "link-unavailable") {
		const reason =
			"reason" in linkInfo
				? (linkInfo as { reason?: string })?.reason
				: undefined;

		return (
			<div className="flex min-h-screen w-full items-center justify-center bg-muted/30 p-4">
				<Card className="w-full max-w-md">
					<CardHeader className="text-center">
						<div className="mx-auto mb-4 flex h-12 w-12 items-center justify-center rounded-full bg-muted">
							{reason === "expired" && (
								<Clock className="h-6 w-6 text-muted-foreground" />
							)}
							{reason === "revoked" && (
								<X className="h-6 w-6 text-muted-foreground" />
							)}
							{reason === "exhausted" && (
								<Check className="h-6 w-6 text-muted-foreground" />
							)}
						</div>
						<CardTitle>
							{reason === "expired" && m.share_access_expired_title()}
							{reason === "revoked" && m.share_access_revoked_title()}
							{reason === "exhausted" && m.share_access_exhausted_title()}
							{!reason && m.share_access_unavailable_title()}
						</CardTitle>
						<CardDescription>
							{reason === "expired" && m.share_access_expired_description()}
							{reason === "revoked" && m.share_access_revoked_description()}
							{reason === "exhausted" && m.share_access_exhausted_description()}
							{!reason && m.share_access_unavailable_description()}
						</CardDescription>
					</CardHeader>
					<CardFooter className="justify-center">
						<Link to="/">
							<Button variant="outline">{m.share_access_action_home()}</Button>
						</Link>
					</CardFooter>
				</Card>
			</div>
		);
	}

	// Decryption error — including a link opened without its `#` fragment key,
	// which is caught up-front so the recipient cannot burn the link on an
	// access that could never have decrypted.
	if (stage === "missing-key" || stage === "failed") {
		return (
			<div className="flex min-h-screen w-full items-center justify-center bg-muted/30 p-4">
				<Card className="w-full max-w-md">
					<CardHeader className="text-center">
						<div className="mx-auto mb-4 flex h-12 w-12 items-center justify-center rounded-full bg-destructive/10">
							<AlertCircle className="h-6 w-6 text-destructive" />
						</div>
						<CardTitle>{m.share_access_error_title()}</CardTitle>
						<CardDescription role="alert">
							{stage === "missing-key"
								? m.share_access_error_missing_key()
								: m.share_access_error_decrypt()}
						</CardDescription>
					</CardHeader>
					<CardFooter className="justify-center">
						<Link to="/">
							<Button variant="outline">{m.share_access_action_home()}</Button>
						</Link>
					</CardFooter>
				</Card>
			</div>
		);
	}

	// Show decrypted item
	if (stage === "revealed" && decryptedItem) {
		return (
			<div className="flex min-h-screen w-full items-center justify-center bg-muted/30 p-4">
				<Card className="w-full max-w-lg">
					<CardHeader>
						<div className="flex items-center gap-3">
							<div className="flex h-10 w-10 items-center justify-center rounded-lg bg-primary text-primary-foreground">
								<ShieldCheck className="h-6 w-6" />
							</div>
							<div>
								<CardTitle>{decryptedItem.title}</CardTitle>
								<CardDescription>
									{categoryTitles[decryptedItem.category]()}
								</CardDescription>
							</div>
						</div>
					</CardHeader>
					<CardContent>
						<SharedItemDisplay item={decryptedItem} />
					</CardContent>
					<CardFooter className="justify-between text-muted-foreground text-xs">
						<span className="flex items-center gap-1">
							<Lock className="h-3 w-3" />
							{m.share_access_item_encrypted()}
						</span>
						{expiresAt && (
							<span className="flex items-center gap-1">
								<Calendar className="h-3 w-3" />
								{m.share_access_item_expires({ date: formatDate(expiresAt) })}
							</span>
						)}
					</CardFooter>
				</Card>
			</div>
		);
	}

	// Email-restricted mode - the code-entry step is itself the explicit gate:
	// nothing is consumed until a valid 6-digit code is submitted.
	if (stage === "email-verification") {
		return (
			<div className="flex min-h-screen w-full items-center justify-center bg-muted/30 p-4">
				<Card className="w-full max-w-md">
					<CardHeader className="text-center">
						<div className="mx-auto mb-4 flex items-center gap-2">
							<div className="flex h-10 w-10 items-center justify-center rounded-lg bg-primary text-primary-foreground">
								<ShieldCheck className="h-6 w-6" />
							</div>
							<span className="font-bold text-xl">Bittery</span>
						</div>
						<div className="mx-auto mb-4 flex h-16 w-16 items-center justify-center rounded-full bg-primary/10">
							<Mail className="h-8 w-8 text-primary" />
						</div>
						<CardTitle>{m.share_access_email_title()}</CardTitle>
						<CardDescription>
							{emailSent
								? m.share_access_email_description_code()
								: m.share_access_email_description()}
						</CardDescription>
					</CardHeader>
					<CardContent>
						{!emailSent ? (
							<form
								onSubmit={(e) => {
									e.preventDefault();
									requestVerificationMutation.mutate();
								}}
								className="space-y-4"
							>
								<div className="space-y-2">
									<Label htmlFor="email">{m.share_access_email_label()}</Label>
									<Input
										id="email"
										type="email"
										placeholder="you@example.com"
										value={email}
										onChange={(e) => setEmail(e.target.value)}
										required
									/>
								</div>
								<Button
									type="submit"
									className="w-full"
									disabled={requestVerificationMutation.isPending || !email}
								>
									{requestVerificationMutation.isPending ? (
										<Loader2 className="mr-2 h-4 w-4 animate-spin" />
									) : (
										<Mail className="mr-2 h-4 w-4" />
									)}
									{m.share_access_email_action_send_code()}
								</Button>
							</form>
						) : (
							<form
								onSubmit={(e) => {
									e.preventDefault();
									verifyAndAccessMutation.mutate();
								}}
								className="space-y-4"
							>
								<div className="space-y-2">
									<Label htmlFor="code">
										{m.share_access_email_code_label()}
									</Label>
									<Input
										id="code"
										type="text"
										placeholder="123456"
										maxLength={6}
										value={verificationCode}
										onChange={(e) =>
											setVerificationCode(e.target.value.replace(/\D/g, ""))
										}
										required
										className="text-center font-mono text-2xl tracking-widest"
									/>
									<p className="text-center text-muted-foreground text-xs">
										{m.share_access_email_code_sent_to({ email })}
									</p>
								</div>
								{isOneTimeUse && (
									<OneTimeUseWarning
										message={m.share_access_gate_one_time_warning()}
									/>
								)}
								<Button
									type="submit"
									className="w-full"
									disabled={
										verifyAndAccessMutation.isPending ||
										verificationCode.length !== 6
									}
								>
									{verifyAndAccessMutation.isPending ? (
										<Loader2 className="mr-2 h-4 w-4 animate-spin" />
									) : (
										<Check className="mr-2 h-4 w-4" />
									)}
									{m.share_access_email_action_verify()}
								</Button>
								<Button
									type="button"
									variant="ghost"
									className="w-full"
									onClick={() => {
										setEmailSent(false);
										setVerificationCode("");
									}}
								>
									{m.share_access_email_action_change()}
								</Button>
							</form>
						)}
					</CardContent>
				</Card>
			</div>
		);
	}

	// Anyone mode - access in flight after the recipient confirmed
	if (stage === "revealing") {
		return (
			<div className="flex min-h-screen w-full items-center justify-center bg-muted/30 p-4">
				<Card className="w-full max-w-md">
					<CardContent className="flex flex-col items-center justify-center py-12">
						<Loader2 className="h-8 w-8 animate-spin text-primary" />
						<p className="mt-4 text-muted-foreground">
							{m.share_access_decrypting()}
						</p>
					</CardContent>
				</Card>
			</div>
		);
	}

	// Anyone mode - the gate. Nothing has been consumed yet; only the button
	// below calls `share.accessPublic`.
	return (
		<div className="flex min-h-screen w-full items-center justify-center bg-muted/30 p-4">
			<Card className="w-full max-w-md">
				<CardHeader className="text-center">
					<div className="mx-auto mb-4 flex items-center gap-2">
						<div className="flex h-10 w-10 items-center justify-center rounded-lg bg-primary text-primary-foreground">
							<ShieldCheck className="h-6 w-6" />
						</div>
						<span className="font-bold text-xl">Bittery</span>
					</div>
					<CardTitle>
						{isOneTimeUse
							? m.share_access_gate_title_one_time()
							: m.share_access_gate_title()}
					</CardTitle>
					<CardDescription>
						{isOneTimeUse
							? m.share_access_gate_description_one_time()
							: m.share_access_gate_description()}
					</CardDescription>
				</CardHeader>
				<CardContent className="space-y-4">
					<dl className="divide-y rounded-lg border bg-card text-sm">
						<div className="flex items-center justify-between gap-4 px-3 py-2">
							<dt className="text-muted-foreground">
								{m.share_access_gate_label_access()}
							</dt>
							<dd className="text-right">
								{linkInfo.accessMode === "email-restricted"
									? m.share_access_gate_access_email_restricted()
									: m.share_access_gate_access_anyone()}
							</dd>
						</div>
						<div className="flex items-center justify-between gap-4 px-3 py-2">
							<dt className="text-muted-foreground">
								{m.share_access_gate_label_usage()}
							</dt>
							<dd className="text-right">
								{isOneTimeUse
									? m.share_access_gate_usage_one_time()
									: m.share_access_gate_usage_multi()}
							</dd>
						</div>
						{expiresAt && (
							<div className="flex items-center justify-between gap-4 px-3 py-2">
								<dt className="text-muted-foreground">
									{m.share_access_gate_label_expires()}
								</dt>
								<dd className="flex items-center gap-1 text-right">
									<Calendar className="size-3.5 text-muted-foreground" />
									{formatDateTime(expiresAt, {
										dateStyle: "medium",
										timeStyle: "short",
									})}
								</dd>
							</div>
						)}
					</dl>
					{isOneTimeUse && (
						<OneTimeUseWarning
							message={m.share_access_gate_one_time_warning()}
						/>
					)}
				</CardContent>
				<CardFooter className="flex-col gap-3">
					<Button
						type="button"
						className="w-full"
						onClick={() => revealMutation.mutate()}
						data-testid="share-reveal-button"
					>
						<Eye className="mr-2 h-4 w-4" />
						{isOneTimeUse
							? m.share_access_gate_action_reveal_one_time()
							: m.share_access_gate_action_reveal()}
					</Button>
					<p className="flex items-start gap-1.5 text-muted-foreground text-xs">
						<Lock aria-hidden className="mt-0.5 size-3 shrink-0" />
						{m.share_access_gate_privacy_note()}
					</p>
				</CardFooter>
			</Card>
		</div>
	);
}

function OneTimeUseWarning({ message }: { message: string }) {
	return (
		<div className="flex gap-2 rounded-lg border border-warning/30 bg-warning/10 p-3 text-sm">
			<TriangleAlert
				aria-hidden
				className="mt-0.5 size-4 shrink-0 text-warning"
			/>
			<p>{message}</p>
		</div>
	);
}

function SharedItemDisplay({ item }: { item: SharedItemPayload }) {
	const { m } = useI18n();
	const fullName = [item.firstName, item.middleName, item.lastName]
		.filter(Boolean)
		.join(" ");

	return (
		<div className="space-y-4">
			<SharedField
				label={m.vaults_detail_items_detail_login_field_website()}
				value={item.url}
				isLink
			/>
			<SharedField
				label={m.vaults_detail_items_detail_login_field_username()}
				value={item.username}
			/>
			<SharedField
				label={m.vaults_detail_items_detail_login_field_password()}
				value={item.password}
				isSecret
			/>
			<SharedField
				label={m.vaults_detail_items_detail_credit_card_field_cardholder_name()}
				value={item.cardholderName}
			/>
			<SharedField
				label={m.vaults_detail_items_detail_credit_card_field_card_number()}
				value={item.cardNumber}
				isSecret
			/>
			<SharedField
				label={m.vaults_detail_items_detail_credit_card_field_expiry_date()}
				value={item.expiryDate}
			/>
			<SharedField
				label={m.vaults_detail_items_detail_credit_card_field_cvv()}
				value={item.cvv}
				isSecret
			/>
			<SharedField
				label={m.share_access_item_field_full_name()}
				value={fullName}
			/>
			<SharedField
				label={m.vaults_detail_items_form_identity_field_email()}
				value={item.email}
			/>
			<SharedField
				label={m.vaults_detail_items_form_identity_field_social_security_number()}
				value={item.ssn}
				isSecret
			/>
			<SharedField
				label={m.share_access_item_field_totp_secret()}
				value={item.totpSecret}
				isMono
			/>
			<SharedText label={m.ext_detail_label_note()} value={item.note} />
			<SharedText
				label={m.vaults_detail_items_form_field_notes_label()}
				value={item.notes}
			/>
		</div>
	);
}

/** One value the recipient can copy. A secret one starts hidden. */
function SharedField({
	label,
	value,
	isSecret = false,
	isMono = isSecret,
	isLink = false,
}: {
	label: string;
	value: string | undefined;
	isSecret?: boolean;
	isMono?: boolean;
	isLink?: boolean;
}) {
	const { m } = useI18n();
	const id = useId();
	const [isShown, setIsShown] = useState(!isSecret);
	if (!value) return null;

	return (
		<div className="space-y-1">
			<Label htmlFor={id} className="text-muted-foreground text-xs">
				{label}
			</Label>
			<div className="flex gap-2">
				<Input
					id={id}
					type={isShown ? "text" : "password"}
					value={value}
					readOnly
					className={cn("flex-1", isMono && "font-mono")}
				/>
				{isSecret && (
					<Button
						size="icon"
						variant="outline"
						onClick={() => setIsShown(!isShown)}
						aria-label={
							isShown
								? m.vaults_detail_items_detail_action_hide_field({ label })
								: m.vaults_detail_items_detail_action_show_field({ label })
						}
					>
						{isShown ? (
							<EyeOff className="h-4 w-4" />
						) : (
							<Eye className="h-4 w-4" />
						)}
					</Button>
				)}
				<Button
					size="icon"
					variant="outline"
					onClick={() => copyWithToast(value, label, m)}
					aria-label={m.vaults_detail_items_detail_action_copy_field({ label })}
				>
					<Copy className="h-4 w-4" />
				</Button>
				{isLink && (
					<Button
						size="icon"
						variant="outline"
						onClick={() => window.open(value, "_blank")}
						aria-label={m.vaults_detail_items_detail_action_open_field({
							label,
						})}
					>
						<ExternalLink className="h-4 w-4" />
					</Button>
				)}
			</div>
		</div>
	);
}

function SharedText({
	label,
	value,
}: {
	label: string;
	value: string | undefined;
}) {
	if (!value) return null;
	return (
		<div className="space-y-1">
			<Label className="text-muted-foreground text-xs">{label}</Label>
			<div className="rounded-lg border bg-muted/50 p-4">
				<pre className="whitespace-pre-wrap font-sans text-sm">{value}</pre>
			</div>
		</div>
	);
}
