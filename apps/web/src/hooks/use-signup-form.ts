import type { RuntimeSignupKit } from "@bittery/client-runtime/client";
import {
	errorText,
	mayHaveBeenApplied,
} from "@bittery/client-runtime/presentation";
import { useRuntimeClient } from "@bittery/client-runtime/react";
import {
	createApiClientForServer,
	getDefaultServerUrl,
} from "@bittery/shared/api-client-factory";
import { apiQueryKeys } from "@bittery/shared/api-query";
import { isRemoteHttpServer } from "@bittery/shared/server-transport-policy";
import { toast } from "@bittery/ui";
import { useForm } from "@tanstack/react-form";
import { useMutation, useQuery } from "@tanstack/react-query";
import { useNavigate } from "@tanstack/react-router";
import { useEffect, useMemo, useState } from "react";
import { downloadSignupKit } from "@/lib/signup-kit";
import { useI18n } from "@/providers/i18n-provider";

type SignupFormValues = {
	email: string;
	password: string;
	name: string;
};

/** Runs from the request until the new Account's page is open. It outlives the form. */
export const SIGNUP_MUTATION_KEY = ["signup"];

export type SignupForm = ReturnType<typeof useSignupForm>;

/**
 * The keys of the Account to be. Core creates and keeps them, and this page only shows them in the
 * Emergency Kit. A signup that ended without an Account needs new ones.
 */
function useSignupKit() {
	const { m } = useI18n();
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
				if (!left) toast.error(m.auth_signup_error_keys_unavailable());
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
					? m.auth_recover_toast_kit_pdf_downloaded()
					: m.auth_recover_toast_kit_text_downloaded(),
			);
		},
		replace: () => setAttempt((current) => current + 1),
	};
}

/** One signup: the first person on a Server, or somebody with an Invitation. */
export function useSignupForm({
	invitationToken,
	redirectTo,
	onSwitchToSignIn,
}: {
	invitationToken?: string;
	redirectTo?: string;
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
	const kit = useSignupKit();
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
	const isInvitationSignup = invitation !== undefined;

	const signupEmail = (value: SignupFormValues) =>
		(invitation?.email ?? value.email).trim().toLowerCase();

	const register = async (value: SignupFormValues) => {
		let accountId: string | null;
		try {
			({ accountId } = await runtimeClient.completeSignup({
				serverUrl,
				insecureTransportConfirmed,
				email: signupEmail(value),
				name: value.name,
				masterPassword: value.password,
				invitationToken: isInvitationSignup ? (invitationToken ?? null) : null,
			}));
		} catch (error) {
			const unknown = mayHaveBeenApplied(error);
			setEnded(unknown ? "outcomeUnknown" : "notCreated");
			if (!unknown)
				toast.error(errorText(error, m.auth_signup_error_not_created()));
			kit.replace();
			return;
		}
		if (accountId === null) {
			toast.warning(m.auth_signup_toast_created_sign_in_again());
			onSwitchToSignIn();
			return;
		}
		toast.success(m.auth_signup_toast_account_created());
		toast.success(m.auth_signup_toast_quick_unlock());
		// The Server accepts the invitation during the signup.
		await navigate({
			href: isInvitationSignup ? "/team" : (redirectTo ?? "/vaults"),
		});
	};

	const registration = useMutation({
		mutationKey: SIGNUP_MUTATION_KEY,
		// Core refuses at once without a connection. A paused request would look like a slow one.
		networkMode: "always",
		// The input holds the master password.
		gcTime: 0,
		mutationFn: register,
	});

	const form = useForm({
		defaultValues: {
			email: "",
			password: "",
			name: "",
		} as SignupFormValues,
		onSubmit: async ({ value }) => {
			if (!kit.downloaded) {
				toast.error(m.auth_signup_button_download_kit_to_continue());
				return;
			}
			await registration.mutateAsync(value);
		},
	});

	return {
		form,
		kit,
		pending: registration.isPending,
		ended,
		invitation,
		isInvitationSignup,
		isInvitationLoading: !!invitationToken && invitationQuery.isLoading,
		isInvitationInvalid: !!invitationToken && invitationQuery.isError,
		/** Unknown for a moment, because only the Server knows whether somebody signed up before. */
		isSignupOpenUnknown: !invitationToken && registrationStatusQuery.isLoading,
		isSignupClosed:
			!invitationToken &&
			registrationStatusQuery.data?.allowPublicSignup === false,
		transportAllowed,
		insecureTransportConfirmed,
		setInsecureTransportConfirmed,
	};
}
