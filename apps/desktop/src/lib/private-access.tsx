import {
	AddressCode,
	AddressToCopy,
	isLocalServer,
	SettingRow,
	SettingText,
} from "@bittery/app";
import { errorText } from "@bittery/client-runtime/presentation";
import {
	useRuntimeAccountIdentity,
	useRuntimeClient,
	useRuntimeSession,
} from "@bittery/client-runtime/react";
import { useI18n } from "@bittery/i18n/react";
import { announce, Button, Input, Switch } from "@bittery/ui";
import { IconNetwork } from "@bittery/ui/icons";
import { useQuery } from "@tanstack/react-query";
import { useEffect, useRef, useState } from "react";
import type { PrivateAccessStatus } from "../generated/tauri-commands";
import {
	privateAccessStatus,
	requestPrivateNetworks,
	startPrivateAccess,
	stopPrivateAccess,
} from "./native";

export function PrivateAccessSetting() {
	const { m } = useI18n();
	const identity = useRuntimeAccountIdentity();
	const { accountId } = useRuntimeSession();
	if (!accountId || !identity) return null;
	if (!isLocalServer(identity.serverUrl))
		return <Routes key={accountId} accountId={accountId} />;
	return (
		<SettingRow
			id="privateAccess"
			sign={<IconNetwork />}
			name={m.private_access()}
			state={m.private_access_what()}
		>
			<Networks />
		</SettingRow>
	);
}

// The whole addresses stay with the open card. Never put them into a query or mutation cache.
function Networks() {
	const { m } = useI18n();
	const [status, setStatus] = useState<PrivateAccessStatus>();
	const [scan, setScan] = useState(false);
	const [selection, select] = useState("");
	const [busy, setBusy] = useState<"starting" | "stopping" | null>(null);
	const turn = useRef(0);
	const [failed, fail] = useState(false);
	const [unreadable, setUnreadable] = useState(false);
	useEffect(() => {
		if (busy) return;
		let current = true;
		let timer: ReturnType<typeof setTimeout>;
		const read = async () => {
			try {
				const next = await privateAccessStatus(scan);
				if (current) {
					setStatus(next);
					setUnreadable(false);
				}
			} catch {
				if (current) {
					setStatus(undefined);
					setUnreadable(true);
				}
			}
			if (current) timer = setTimeout(read, 2000);
		};
		void read();
		return () => {
			current = false;
			clearTimeout(timer);
		};
	}, [busy, scan]);
	const choices = status?.networks ?? [];
	const selected = choices.find((network) => network.id === selection);
	const enabled = !!status?.enabled;
	async function findNetworks() {
		try {
			await requestPrivateNetworks();
			setScan(true);
		} catch {
			fail(true);
		}
	}
	async function change(on: boolean) {
		if (busy === "stopping" || (on && (busy || !selected))) return;
		const operation = ++turn.current;
		setBusy(on ? "starting" : "stopping");
		fail(false);
		try {
			if (on) await startPrivateAccess({ networkId: selection });
			else await stopPrivateAccess();
			// Don't wait for a new adapter scan to acknowledge Off. A pending
			// enable from before Off must never put its code back on the screen.
			const next = on
				? await privateAccessStatus(false)
				: { enabled: false, addresses: [], networks: [] };
			if (operation !== turn.current) return;
			select("");
			setStatus(next);
			announce(on ? m.private_access_on() : m.private_access_off());
		} catch {
			if (operation === turn.current) fail(true);
		} finally {
			if (operation === turn.current) setBusy(null);
		}
	}
	return (
		<div className="grid gap-3 pb-2">
			<SettingText>{m.private_access_consent()}</SettingText>
			<SettingText>{m.private_access_firewall()}</SettingText>
			{!scan && (
				<>
					<SettingText>{m.private_access_location()}</SettingText>
					<Button disabled={!!busy} onClick={() => void findNetworks()}>
						{m.private_access_find()}
					</Button>
				</>
			)}
			{enabled && !status?.addresses.length && (
				<SettingText role="status">{m.private_access_waiting()}</SettingText>
			)}
			{choices.length > 0 && (
				<fieldset className="grid gap-2" disabled={!!busy}>
					<legend className="mb-1 font-medium">
						{m.private_access_choose()}
					</legend>
					{choices.map((network) => (
						<label key={network.id} className="flex items-center gap-2">
							<input
								type="radio"
								name="network"
								value={network.id}
								checked={selection === network.id}
								onChange={() => {
									fail(false);
									select(network.id);
								}}
							/>
							{network.wifi
								? m.private_access_wifi()
								: m.private_access_tunnel()}{" "}
							· {network.name} · {network.origin}
						</label>
					))}
				</fieldset>
			)}
			{scan && status && !enabled && choices.length === 0 && (
				<SettingText role="status">{m.private_access_none()}</SettingText>
			)}
			<div className="flex items-center justify-between gap-3">
				<span className="font-medium">{m.private_access()}</span>
				<Switch
					aria-label={m.private_access()}
					checked={enabled || busy === "starting"}
					disabled={busy === "stopping" || (!enabled && !selected && !busy)}
					onCheckedChange={(next) => void change(next)}
				/>
			</div>
			{enabled && selected && (
				<Button disabled={!!busy} onClick={() => void change(true)}>
					{m.private_access_also()}
				</Button>
			)}
			{(failed || unreadable) && (
				<div role="alert" className="grid gap-2 text-danger-ink">
					{m.private_access_failed()}
					{!status && (
						<Button disabled={!!busy} onClick={() => void change(false)}>
							{m.private_access_stop()}
						</Button>
					)}
				</div>
			)}
			{!!status?.addresses.length && (
				<>
					<SettingText>{m.private_access_pair()}</SettingText>
					<SettingText>{m.private_access_kit()}</SettingText>
					{status?.addresses.map((address) => (
						<div
							key={address}
							className="grid grid-cols-[auto_minmax(0,1fr)] items-center gap-4"
						>
							<AddressCode address={address} />
							<AddressToCopy
								address={address}
								place="private-access"
								label={m.address_yours()}
							/>
						</div>
					))}
					<SettingText>{m.private_access_devices()}</SettingText>
				</>
			)}
			<SettingText>{m.private_access_change()}</SettingText>
		</div>
	);
}

function Routes({ accountId }: { accountId: string }) {
	const { m } = useI18n();
	const runtime = useRuntimeClient();
	const read = useQuery({
		queryKey: ["server-routes", accountId],
		queryFn: () => runtime.readServerRoutes({ accountId }),
		networkMode: "always",
	});
	if (!read.data) return null;
	return (
		<SettingRow
			id="privateAccess"
			name={m.private_routes()}
			state={m.private_routes_what()}
			sign={<IconNetwork />}
		>
			<RouteForm
				accountId={accountId}
				origins={read.data}
				reload={read.refetch}
			/>
		</SettingRow>
	);
}

function RouteForm({
	accountId,
	origins,
	reload,
}: {
	accountId: string;
	origins: string[];
	reload: () => Promise<unknown>;
}) {
	const { m } = useI18n();
	const runtime = useRuntimeClient();
	const [typed, write] = useState("");
	const [busy, setBusy] = useState(false);
	const [problem, setProblem] = useState("");
	async function change(address: string, remove: boolean) {
		if (busy) return;
		setBusy(true);
		setProblem("");
		try {
			await runtime.changeServerRoute({ accountId, address, remove });
			if (!remove) write("");
			await reload();
			announce(remove ? m.private_route_removed() : m.private_route_verified());
		} catch (error) {
			setProblem(errorText(error, m.private_route_invalid()));
		} finally {
			setBusy(false);
		}
	}
	return (
		<form
			className="grid gap-3 pb-2"
			onSubmit={(event) => {
				event.preventDefault();
				void change(typed, false);
			}}
		>
			<SettingText>{m.private_routes_text()}</SettingText>
			{origins.map((origin) => (
				<div key={origin} className="flex items-center justify-between gap-2">
					<span className="break-all">{origin}</span>
					<Button
						type="button"
						disabled={busy}
						onClick={() => void change(origin, true)}
					>
						{m.private_route_remove()}
					</Button>
				</div>
			))}
			{origins.length >= 4 ? (
				<SettingText role="status">{m.private_route_limit()}</SettingText>
			) : (
				<>
					<Input
						aria-label={m.server_step_address()}
						type={typed.includes("#") ? "password" : "text"}
						maxLength={2048}
						autoComplete="off"
						spellCheck={false}
						value={typed}
						onChange={(event) => write(event.target.value)}
						disabled={busy}
						placeholder={m.private_route_example()}
					/>
					<Button type="submit" variant="main" disabled={!typed.trim() || busy}>
						{m.private_route_check()}
					</Button>
				</>
			)}
			{problem && (
				<p role="alert" className="text-danger-ink">
					{problem}
				</p>
			)}
		</form>
	);
}
