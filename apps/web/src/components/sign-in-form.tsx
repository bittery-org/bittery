import { RuntimeRequestError } from "@bittery/client-runtime/client";
import {
	deriveActiveAccountDisplayIdentity,
	errorText,
} from "@bittery/client-runtime/presentation";
import {
	useRuntimeClient,
	useRuntimeSession,
} from "@bittery/client-runtime/react";
import {
	createApiClientForServer,
	getDefaultServerUrl,
} from "@bittery/shared/api-client-factory";
import { apiQueryKeys } from "@bittery/shared/api-query";
import { isRemoteHttpServer } from "@bittery/shared/server-transport-policy";
import { Button, Checkbox, Input, Label, toast } from "@bittery/ui";
import { IconLoaderCircle as Loader2 } from "@bittery/ui/icons";
import { useForm } from "@tanstack/react-form";
import { useMutation, useQuery } from "@tanstack/react-query";
import { useNavigate } from "@tanstack/react-router";
import { useMemo, useState } from "react";
import { SecretInput } from "@/components/secret-input";
import { useI18n } from "@/providers/i18n-provider";

export default function SignInForm({
	onSwitchToSignUp,
	redirectTo,
}: {
	onSwitchToSignUp: () => void;
	redirectTo?: string;
}) {
	const { m } = useI18n();
	const session = useRuntimeSession();
	const serverUrl = getDefaultServerUrl();
	const requiresInsecureTransportConfirmation = isRemoteHttpServer(serverUrl);
	const [insecureTransportConfirmed, setInsecureTransportConfirmed] =
		useState(false);
	const ceremonyApiClient = useMemo(
		() =>
			createApiClientForServer(serverUrl, undefined, {
				insecureTransportConfirmed,
				clientPlatform: "web",
			}),
		[insecureTransportConfirmed, serverUrl],
	);
	const isQuickUnlock = session.state === "locked";
	const email = isQuickUnlock
		? (deriveActiveAccountDisplayIdentity(session)?.email ?? "")
		: "";
	const registrationStatusQuery = useQuery({
		queryKey: [
			...apiQueryKeys.auth.registrationStatus,
			serverUrl,
			insecureTransportConfirmed,
		],
		queryFn: async () =>
			(await ceremonyApiClient.auth.registrationStatus()).data,
		enabled:
			!requiresInsecureTransportConfirmation || insecureTransportConfirmed,
	});
	const allowPublicSignup =
		registrationStatusQuery.data?.allowPublicSignup === true;
	const hasInvitationRedirect = !!redirectTo?.startsWith("/invite/");
	const canShowSignup = allowPublicSignup || hasInvitationRedirect;
	const signInTitle = isQuickUnlock
		? m.auth_signin_title_quick_unlock()
		: m.auth_signin_title_default();
	const signInDescription = isQuickUnlock
		? m.auth_signin_description_quick_unlock()
		: m.auth_signin_description_default();

	return (
		<div className="w-full">
			<h1 className="text-center font-semibold text-2xl tracking-tight">
				{signInTitle}
			</h1>
			<p className="mx-auto mt-2 max-w-80 text-center text-muted-foreground text-sm">
				{signInDescription}
			</p>
			<div className="mt-6">
				<SignInFormContent
					key={`${email}:${isQuickUnlock}`}
					initialEmail={email}
					quickUnlockAccountId={isQuickUnlock ? session.accountId : null}
					canShowSignup={canShowSignup}
					serverUrl={serverUrl}
					requiresInsecureTransportConfirmation={
						requiresInsecureTransportConfirmation
					}
					insecureTransportConfirmed={insecureTransportConfirmed}
					setInsecureTransportConfirmed={setInsecureTransportConfirmed}
					ceremonyApiClient={ceremonyApiClient}
					onSwitchToSignUp={onSwitchToSignUp}
					redirectTo={redirectTo}
				/>
			</div>
		</div>
	);
}

function SignInFormContent({
	initialEmail,
	quickUnlockAccountId,
	canShowSignup,
	serverUrl,
	requiresInsecureTransportConfirmation,
	insecureTransportConfirmed,
	setInsecureTransportConfirmed,
	ceremonyApiClient,
	onSwitchToSignUp,
	redirectTo,
}: {
	initialEmail: string;
	/** The locked Account that this form unlocks. `null` asks for everything. */
	quickUnlockAccountId: string | null;
	canShowSignup: boolean;
	serverUrl: string;
	requiresInsecureTransportConfirmation: boolean;
	insecureTransportConfirmed: boolean;
	setInsecureTransportConfirmed: (confirmed: boolean) => void;
	ceremonyApiClient: ReturnType<typeof createApiClientForServer>;
	onSwitchToSignUp: () => void;
	redirectTo?: string;
}) {
	const runtimeClient = useRuntimeClient();
	const { m } = useI18n();
	const navigate = useNavigate();
	const [email, setEmail] = useState(initialEmail);
	const quickUnlockActive = quickUnlockAccountId !== null;

	// Ends the Session and forgets the Secret Key, but keeps the Account: nobody has proved here that it
	// is theirs. Core then says that nobody is signed in, and this form asks for everything.
	const differentAccount = useMutation({
		mutationFn: async (accountId: string) => {
			await runtimeClient.signOut(accountId);
			runtimeClient.selectAccount(null);
		},
		onError: () => toast.error(m.auth_signin_different_account_incomplete()),
	});
	const { data: emailCheck } = useQuery({
		queryKey: [
			"api",
			"v1",
			"auth",
			"email-checks",
			email,
			serverUrl,
			insecureTransportConfirmed,
		],
		queryFn: async () =>
			(await ceremonyApiClient.auth.checkEmail({ email })).data,
		enabled:
			!quickUnlockActive &&
			email.includes("@") &&
			(!requiresInsecureTransportConfirmation || insecureTransportConfirmed),
		staleTime: 60 * 1000,
		retry: false,
	});

	const loginMutation = useMutation({
		mutationFn: async (input: {
			email: string;
			password: string;
			secretKey: string;
		}) => {
			if (quickUnlockAccountId !== null)
				return runtimeClient.quickUnlock({
					accountId: quickUnlockAccountId,
					masterPassword: input.password,
				});
			return runtimeClient.signIn({
				serverUrl,
				email: input.email.trim().toLowerCase(),
				masterPassword: input.password,
				secretKey: input.secretKey,
				insecureTransportConfirmed,
			});
		},
		onSuccess: () => {
			toast.success(m.toast_auth_signin_success());
			// `href` keeps the search parameters of the requested page.
			navigate({ href: redirectTo ?? "/vaults" });
		},
		onError: (error) => {
			const wrongCredentials = quickUnlockActive
				? m.auth_signin_error_unlock()
				: m.auth_signin_error_sign_in();
			toast.error(
				error instanceof RuntimeRequestError &&
					error.code === "CREDENTIALS_REJECTED"
					? wrongCredentials
					: errorText(error),
			);
			document.getElementById("password")?.focus();
		},
	});

	const form = useForm({
		defaultValues: {
			email: initialEmail,
			password: "",
			secretKey: "",
		},
		onSubmit: async ({ value }) => {
			if (
				!quickUnlockActive &&
				requiresInsecureTransportConfirmation &&
				!insecureTransportConfirmed
			) {
				toast.error(m.auth_insecure_http_confirmation_required());
				return;
			}
			// `onError` has told the person already.
			await loginMutation.mutateAsync(value).catch(() => {});
		},
	});

	const handleEmailBlur = (newEmail: string) => {
		if (newEmail?.includes("@")) {
			setEmail(newEmail.trim().toLowerCase());
		}
	};

	return (
		<form
			onSubmit={(e) => {
				e.preventDefault();
				e.stopPropagation();
				form.handleSubmit();
			}}
			className="space-y-4"
			data-testid="signin-form"
		>
			{/* A Quick Unlock the Runtime offers needs the Account id and a password, not an
			    email. The field stays only while there is a known address to show. */}
			<div hidden={quickUnlockActive && initialEmail === ""}>
				<form.Field name="email">
					{(field) => (
						<div className="space-y-2">
							<Label htmlFor={field.name}>{m.auth_signin_label_email()}</Label>
							<Input
								id={field.name}
								name={field.name}
								type="email"
								placeholder={m.auth_signin_placeholder_email()}
								value={field.state.value}
								onBlur={(e) => {
									field.handleBlur();
									handleEmailBlur(e.target.value);
								}}
								onChange={(e) => field.handleChange(e.target.value)}
								required
								disabled={quickUnlockActive}
								className="h-10"
							/>
						</div>
					)}
				</form.Field>
			</div>

			{emailCheck?.secretKeyHint && !quickUnlockActive && (
				<div className="rounded-md bg-muted px-3 py-2 text-muted-foreground text-xs">
					<span className="font-medium">{m.auth_signin_hint()}:</span>{" "}
					{emailCheck.secretKeyHint}
				</div>
			)}

			{!quickUnlockActive && (
				<div>
					<form.Field name="secretKey">
						{(field) => (
							<div className="space-y-2">
								<Label htmlFor={field.name}>
									{m.auth_signin_label_secret_key()}
								</Label>
								<SecretInput
									id={field.name}
									label={m.auth_signin_label_secret_key()}
									name={field.name}
									value={field.state.value}
									onBlur={field.handleBlur}
									onChange={(e) => field.handleChange(e.target.value)}
									placeholder={m.auth_signin_placeholder_secret_key()}
									required
									className="font-mono"
								/>
							</div>
						)}
					</form.Field>
				</div>
			)}

			<div>
				<form.Field name="password">
					{(field) => (
						<div className="space-y-2">
							<div className="flex items-center justify-between">
								<Label htmlFor={field.name}>
									{m.auth_signin_label_password()}
								</Label>
								{!quickUnlockActive && (
									<button
										type="button"
										onClick={() => navigate({ to: "/recover" })}
										className="text-muted-foreground text-xs underline-offset-4 hover:text-foreground hover:underline"
									>
										{m.auth_signin_forgot_password()}
									</button>
								)}
							</div>
							<SecretInput
								id={field.name}
								label={m.auth_signin_label_password()}
								name={field.name}
								value={field.state.value}
								onBlur={field.handleBlur}
								onChange={(e) => field.handleChange(e.target.value)}
								required
							/>
						</div>
					)}
				</form.Field>
			</div>

			{requiresInsecureTransportConfirmation ? (
				<Label
					htmlFor="insecure-http-confirmation"
					className="flex cursor-pointer items-start gap-2.5 rounded-md border bg-foreground/3 px-3 py-2.5 font-normal transition-colors hover:bg-foreground/5"
				>
					<Checkbox
						id="insecure-http-confirmation"
						checked={insecureTransportConfirmed}
						onCheckedChange={(checked) =>
							setInsecureTransportConfirmed(checked === true)
						}
					/>
					<span className="grid gap-0.5">
						<span>{m.auth_insecure_http_confirmation_label()}</span>
						<span className="text-muted-foreground text-xs">
							{m.auth_insecure_http_confirmation_description()}
						</span>
					</span>
				</Label>
			) : null}

			<Button
				variant="main"
				type="submit"
				className="h-10 w-full font-medium"
				disabled={loginMutation.isPending}
				data-testid="signin-submit-button"
			>
				{loginMutation.isPending ? (
					<>
						<Loader2 size={16} className="mr-2 animate-spin" />
						{m.auth_signin_button_signing_in()}
					</>
				) : quickUnlockActive ? (
					m.auth_signin_button_unlock_vault()
				) : (
					m.auth_signin_button_sign_in()
				)}
			</Button>

			{quickUnlockActive && (
				<>
					<Button
						type="button"
						variant="link"
						disabled={differentAccount.isPending}
						onClick={() => differentAccount.mutate(quickUnlockAccountId)}
						className="w-full text-muted-foreground"
						data-testid="use-different-account"
					>
						{differentAccount.isPending
							? m.auth_signin_button_different_account_busy()
							: m.auth_signin_button_different_account()}
					</Button>
					{canShowSignup && (
						<div className="mt-2 text-center text-muted-foreground text-sm">
							{m.auth_signin_signup_need_different_account()}{" "}
							<button
								type="button"
								onClick={onSwitchToSignUp}
								className="font-medium text-primary underline-offset-4 hover:underline"
							>
								{m.auth_signin_signup_create_another_account()}
							</button>
						</div>
					)}
				</>
			)}

			{!quickUnlockActive &&
				(canShowSignup ? (
					<div className="mt-4 text-center text-muted-foreground text-sm">
						{m.auth_signin_signup_prefix()}{" "}
						<button
							type="button"
							onClick={onSwitchToSignUp}
							className="font-medium text-primary underline-offset-4 hover:underline"
						>
							{m.auth_signin_signup_button()}
						</button>
					</div>
				) : (
					<div className="mt-4 text-center text-muted-foreground text-sm">
						{m.auth_signin_signup_closed()}
					</div>
				))}
		</form>
	);
}
