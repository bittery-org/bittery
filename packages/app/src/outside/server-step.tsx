import { useI18n } from "@bittery/i18n/react";
import {
	InsecureTransportError,
	isRemoteHttpServer,
} from "@bittery/shared/server-transport-policy";
import { normalizeServerUrl } from "@bittery/shared/server-url";
import { Button, Field, Input, Switch } from "@bittery/ui";
import { useState } from "react";
import type { AccountServer, ConnectToServer } from "./account-server";
import { OutsideForm, outsideGround, PageHead } from "./outside-page";
import { useAttempt } from "./use-attempt";

/** Whatever somebody writes for an address, as one that requests can go to. */
const readAddress = (address: string) =>
	normalizeServerUrl(address, {
		operatorEnabled: true,
		accountConfirmed: true,
	});

/** The first question of an app that did not come from a Server: where is it? */
export function ServerStep({
	address,
	onAddressChange,
	connect,
	onFound,
}: {
	address: string;
	onAddressChange: (address: string) => void;
	connect: ConnectToServer;
	onFound: (server: Omit<AccountServer, "askAgain">) => void;
}) {
	const { m } = useI18n();
	const search = useAttempt();
	const [error, setError] = useState<string>();
	const [allowsHttp, setAllowsHttp] = useState(false);
	const url = readAddress(address);
	const needsConsent = url !== null && isRemoteHttpServer(url);

	const look = () =>
		search.run(async () => {
			if (url === null) return setError(m.server_step_nobody());
			const server = connect(url, allowsHttp);
			try {
				await server.api.meta.get();
			} catch (cause) {
				return setError(
					cause instanceof InsecureTransportError &&
						cause.reason === "OPERATOR_DISABLED"
						? m.server_step_https_only()
						: m.server_step_nobody(),
				);
			}
			onFound(server);
		});

	return (
		<main className={`${outsideGround} grid min-h-dvh content-start`}>
			<div className="mx-auto w-[min(25rem,100%-2.5rem)] phone:w-[calc(100%-4.5rem)] pt-[calc(var(--frame-top)+clamp(2rem,11dvh,7.5rem))] low:pt-[calc(var(--frame-top)+clamp(1rem,6dvh,3rem))] phone:pt-[calc(var(--frame-top)+1.5rem)]">
				<PageHead title={m.server_step_title()} step={[1, 4]}>
					{m.server_step_text()}
				</PageHead>
				<OutsideForm onSubmit={look} testId="server-form">
					<Field label={m.server_step_address()} error={error} isTall>
						<Input
							id="server"
							autoFocus
							inputMode="url"
							autoCapitalize="off"
							placeholder={m.server_step_placeholder()}
							value={address}
							onValueChange={(next) => {
								setError(undefined);
								onAddressChange(next);
							}}
						/>
					</Field>
					{needsConsent && (
						// biome-ignore lint/a11y/noLabelWithoutControl: the switch inside is one
						<label className="flex cursor-pointer items-start gap-3 rounded-in bg-quiet px-4 py-3">
							<span className="flex-1">
								<b className="block font-medium">
									{m.auth_insecure_http_confirmation_label()}
								</b>
								<span className="text-pretty text-ink-soft text-small">
									{m.auth_insecure_http_confirmation_description()}
								</span>
							</span>
							<Switch
								checked={allowsHttp}
								onCheckedChange={setAllowsHttp}
								className="mt-0.5"
							/>
						</label>
					)}
					<Button
						type="submit"
						variant="main"
						size="wide"
						busy={search.isRunning && m.server_step_busy()}
						disabled={needsConsent && !allowsHttp}
					>
						{m.outside_continue()}
					</Button>
				</OutsideForm>
			</div>
		</main>
	);
}
