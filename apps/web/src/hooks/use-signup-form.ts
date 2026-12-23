import {
	RuntimeRequestError,
	type RuntimeSignupKit,
} from "@bittery/client-runtime/client";
import { mayHaveBeenApplied } from "@bittery/client-runtime/presentation";
import { useRuntimeClient } from "@bittery/client-runtime/react";
import {
	createApiClientForServer,
	getDefaultServerUrl,
} from "@bittery/shared/api-client-factory";
import { apiQueryKeys } from "@bittery/shared/api-query";
import type { CloudPlanId } from "@bittery/shared/pricing";
import { isRemoteHttpServer } from "@bittery/shared/server-transport-policy";
import { toast } from "@bittery/ui";
import { useForm } from "@tanstack/react-form";
import { useMutation, useQuery } from "@tanstack/react-query";
import { useNavigate } from "@tanstack/react-router";
import { useEffect, useMemo, useState } from "react";
import { assertRuntimeAuthenticationAllowed } from "@/lib/runtime-authentication";
import { downloadSignupKit } from "@/lib/signup-kit";
import { useI18n } from "@/providers/i18n-provider";

type SignupFormValues = {
	email: string;
	password: string;
	name: string;
	plan: CloudPlanId;
	organizationName: string;
};

/** Runs from the request until the new Account's page is open. It outlives the form. */
export const SIGNUP_MUTATION_KEY = ["signup"];

export type SignupStep = "plan" | "account" | "verify";
type PendingStep = "requestingCode" | "verifyingCode" | "creatingAccount";
export type SignupForm = ReturnType<typeof useSignupForm>;

/** What the Server said about its refusal, or the caller's own words. */
function refusalMessage(error: unknown, fallback: string): string {
	if (error instanceof RuntimeRequestError)
		return error.teamPageProblem?.message ?? fallback;
	return (error instanceof Error && error.message) || fallback;
}

/**
 * The keys of the Account to be. Core creates and keeps them, and this page only shows them in the
 * Emergency Kit. A signup that ended without an Account needs new ones.
 */
function useSignupKit(onFailed: () => void) {
	const runtimeClient = useRuntimeClient();
	const [attempt, setAttempt] = useState(0);
	const [kit, setKit] = useState<RuntimeSignupKit | null>(null);
	const [downloaded, setDownloaded] = useState(false);

	// biome-ignore lint/correctness/useExhaustiveDependencies: a new attempt asks for new keys
	useEffect(() => {
		let left = false;
		setKit(null);
		setDownloaded(false);
		runtimeClient.prepareSignup().then(
			(prepared) => {
				if (!left) setKit(prepared);
			},
			() => {
				if (!left) onFailed();
			},
		);
		return () => {
			left = true;
			void runtimeClient.discardAccountSetup().catch(() => undefined);
		};
	}, [runtimeClient, attempt]);

	return {
		ready: kit !== null,
		downloaded,
		async download() {
			if (!kit) return;
			const result = await downloadSignupKit(kit);
			setDownloaded(true);
			toast.success(
				result === "pdf-downloaded"
					? "Emergency Kit PDF downloaded."
					: "PDF failed. Emergency Kit downloaded as text backup.",
			);
		},
		replace: () => setAttempt((current) => current + 1),
	};
}

/** One signup, for the cloud form and for the form of invitations and self-hosted Servers. */
export function useSignupForm({
	invitationToken,
	redirectTo,
	initialPlan,
	onSwitchToSignIn,
}: {
	invitationToken?: string;
	redirectTo?: string;
	initialPlan?: CloudPlanId;
	onSwitchToSignIn: () => void;
}) {
	const { m } = useI18n();
	const runtimeClient = useRuntimeClient();
	const navigate = useNavigate();
	const serverUrl = getDefaultServerUrl();
	const requiresInsecureTransportConfirmation = isRemoteHttpServer(serverUrl);
	const [insecureTransportConfirmed, setInsecureTransportConfirmed] =
		useState(false);
	const transportAllowed =
		!requiresInsecureTransportConfirmation || insecureTransportConfirmed;
	const publicApi = useMemo(
		() =>
			createApiClientForServer(serverUrl, undefined, {
				insecureTransportConfirmed,
				clientPlatform: "web",
			}),
		[insecureTransportConfirmed, serverUrl],
	);
	const kit = useSignupKit(() =>
		toast.error(m.auth_signup_error_keys_unavailable()),
	);
	const [step, setStep] = useState<SignupStep>(
		initialPlan ? "account" : "plan",
	);
	const [pending, setPending] = useState<PendingStep | null>(null);
	const [code, setCode] = useState("");
	/** The address that the last code went to. */
	const [codeSentTo, setCodeSentTo] = useState("");
	const [verified, setVerified] = useState({ email: "", token: "" });
	/** How the last attempt to create the Account ended. */
	const [ended, setEnded] = useState<"notCreated" | "outcomeUnknown" | null>(
		null,
	);

	const invitationQuery = useQuery({
		queryKey: [
			"api",
			"v1",
			"public",
			"team-invitations",
			invitationToken || "",
			serverUrl,
			insecureTransportConfirmed,
		],
		queryFn: async () =>
			(await publicApi.teams.invitations.public(invitationToken || "")).data,
		enabled: !!invitationToken && transportAllowed,
	});
	const registrationStatusQuery = useQuery({
		queryKey: [
			...apiQueryKeys.auth.registrationStatus,
			serverUrl,
			insecureTransportConfirmed,
		],
		queryFn: async () => (await publicApi.auth.registrationStatus()).data,
		enabled: transportAllowed,
	});
	const invitation = invitationToken ? invitationQuery.data : undefined;
	const registrationStatus = registrationStatusQuery.data;
	const isInvitationSignup = invitation !== undefined;
	const isSelfHostedMode = registrationStatus?.mode === "self-hosted";
	const isCloudSelfServeSignup = !isSelfHostedMode && !isInvitationSignup;
	const isCloudBillingEnabled = registrationStatus?.billingEnabled ?? true;
	const requiresEmailVerification =
		registrationStatus?.requiresEmailVerification ?? true;

	const signupEmail = (value: SignupFormValues) =>
		(invitation?.email ?? value.email).trim().toLowerCase();

	/** Runs one Server step, or tells why it failed. */
	const attempt = async <T>(
		current: PendingStep,
		fallback: string,
		action: () => Promise<T>,
	): Promise<T | undefined> => {
		setPending(current);
		try {
			return await action();
		} catch (error) {
			toast.error(refusalMessage(error, fallback));
			return undefined;
		} finally {
			setPending(null);
		}
	};

	/** Where a finished signup lands. Billing takes over when a paid plan was chosen. */
	const goAfterSignup = async (accountId: string, plan: CloudPlanId) => {
		if (isCloudSelfServeSignup && isCloudBillingEnabled && plan !== "free") {
			try {
				const { url } = await runtimeClient.startBillingCheckout({
					accountId,
					plan,
				});
				window.location.assign(url);
			} catch {
				toast.error(
					"Account created, but checkout could not be started. Open billing to continue.",
				);
				await navigate({ to: "/billing" });
			}
			return;
		}
		// The Server accepts the invitation during the signup.
		await navigate({
			to: isInvitationSignup ? "/team" : (redirectTo ?? "/home"),
		});
	};

	const register = async (value: SignupFormValues, token: string) => {
		const teamName = value.organizationName.trim();
		setPending("creatingAccount");
		let accountId: string | null;
		try {
			assertRuntimeAuthenticationAllowed();
			({ accountId } = await runtimeClient.completeSignup({
				serverUrl,
				insecureTransportConfirmed,
				email: signupEmail(value),
				name: value.name,
				masterPassword: value.password,
				signupVerificationToken: token,
				invitationToken: isInvitationSignup ? (invitationToken ?? null) : null,
				plan: isCloudBillingEnabled ? value.plan : "free",
				organizationName:
					isCloudSelfServeSignup && value.plan === "team" && teamName
						? teamName
						: null,
			}));
		} catch (error) {
			const unknown = mayHaveBeenApplied(error);
			setEnded(unknown ? "outcomeUnknown" : "notCreated");
			if (!unknown)
				toast.error(refusalMessage(error, m.auth_signup_error_not_created()));
			// The emailed code is used up. What it proved holds until the Server says otherwise.
			setCodeSentTo("");
			if (
				error instanceof RuntimeRequestError &&
				error.teamPageProblem?.status === 401
			)
				setVerified({ email: "", token: "" });
			kit.replace();
			setStep("account");
			setPending(null);
			return;
		}
		if (accountId === null) {
			toast.warning(m.auth_signup_toast_created_sign_in_again());
			onSwitchToSignIn();
			return;
		}
		toast.success(m.auth_signup_toast_account_created());
		toast.success(m.auth_signup_toast_quick_unlock());
		await goAfterSignup(accountId, value.plan);
	};

	const registration = useMutation({
		mutationKey: SIGNUP_MUTATION_KEY,
		// Core refuses at once without a connection. A paused request would look like a slow one.
		networkMode: "always",
		// The input holds the master password.
		gcTime: 0,
		mutationFn: (input: { value: SignupFormValues; token: string }) =>
			register(input.value, input.token),
	});
	const createAccount = (value: SignupFormValues, token: string) =>
		registration.mutateAsync({ value, token });

	const requestCode = async (email: string, sentMessage: string) => {
		const sent = await attempt(
			"requestingCode",
			"Failed to send verification code",
			() =>
				publicApi.auth.requestSignupVerification({
					email,
					invitationToken: invitationToken ?? null,
				}),
		);
		if (!sent) return;
		setCodeSentTo(email);
		setCode("");
		setStep("verify");
		toast.success(sentMessage);
	};

	const form = useForm({
		defaultValues: {
			email: "",
			password: "",
			name: "",
			plan: initialPlan ?? "free",
			organizationName: "",
		} as SignupFormValues,
		onSubmit: async ({ value }) => {
			if (!kit.downloaded) {
				toast.error("Please download your Emergency Kit before continuing");
				return;
			}
			if (
				isCloudSelfServeSignup &&
				value.plan === "team" &&
				!value.organizationName.trim()
			) {
				toast.error(m.auth_signup_error_team_name_required());
				return;
			}
			const email = signupEmail(value);
			if (!requiresEmailVerification) await createAccount(value, "");
			else if (verified.email === email)
				await createAccount(value, verified.token);
			else if (codeSentTo === email) setStep("verify");
			else
				await requestCode(email, "Verification code sent. Check your inbox.");
		},
	});

	const submitCode = async () => {
		if (code.length !== 6) {
			toast.error("Enter the 6-digit verification code.");
			return;
		}
		const checked = await attempt(
			"verifyingCode",
			"Failed to verify code",
			async () =>
				(
					await publicApi.auth.verifySignupVerification({
						email: codeSentTo,
						code,
						invitationToken: invitationToken ?? null,
					})
				).data,
		);
		if (!checked) return;
		if (!checked.success || !checked.signupVerificationToken) {
			toast.error("Invalid or expired verification code.");
			return;
		}
		setVerified({ email: codeSentTo, token: checked.signupVerificationToken });
		setCode("");
		await createAccount(form.state.values, checked.signupVerificationToken);
	};

	return {
		form,
		kit,
		step,
		setStep,
		pending,
		code,
		setCode,
		codeSentTo,
		submitCode,
		resendCode: () =>
			requestCode(codeSentTo, "A new verification code has been sent."),
		ended,
		isEmailVerified: (value: SignupFormValues) =>
			verified.email !== "" && verified.email === signupEmail(value),
		invitation,
		isInvitationSignup,
		isInvitationLoading: !!invitationToken && invitationQuery.isLoading,
		isInvitationInvalid: !!invitationToken && invitationQuery.isError,
		isSelfHostedMode,
		isCloudBillingEnabled,
		isSignupClosed:
			!invitationToken &&
			!registrationStatusQuery.isLoading &&
			registrationStatus?.allowPublicSignup === false,
		transportAllowed,
		insecureTransportConfirmed,
		setInsecureTransportConfirmed,
	};
}
