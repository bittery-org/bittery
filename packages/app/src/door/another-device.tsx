import { useRuntimeServerAddress } from "@bittery/client-runtime/react";
import { useI18n } from "@bittery/i18n/react";
import { useEffect, useState } from "react";
import { type CodeCells, codeOf, pathOf } from "../kit/kit-code";
import { isLocalServer } from "../local-server";
import { usePlatform } from "../platform";
import { SettingText } from "../settings/setting-row";
import { AddressToCopy } from "./address-to-copy";
import { OpenInDesktop } from "./open-in-desktop";

/** How one more Device finds the Server. The sign-in there is the same as always. */
export function AnotherDevice() {
	if (isLocalServer(usePlatform().serverUrl)) return null;
	return <ConnectDevice />;
}

function ConnectDevice() {
	const { m } = useI18n();
	const { opensInDesktopApp } = usePlatform();
	const read = useRuntimeServerAddress();
	if (read.status !== "ready")
		return read.status === "loading" ? null : (
			<SettingText className="mt-3">{m.address_unknown()}</SettingText>
		);
	const { address } = read.data;
	return (
		<section
			aria-labelledby="another-device"
			className="mt-4 grid gap-4 pb-1"
			data-testid="another-device"
		>
			<div className="grid grid-cols-[auto_minmax(0,1fr)] items-center gap-6 phone:grid-cols-1 phone:gap-4">
				<AddressCode address={address} />
				<div className="text-pretty text-ink-soft">
					<h3 id="another-device" className="mb-1.5 font-strong text-ink">
						{m.device_another()}
					</h3>
					<ol className="grid list-decimal gap-1.5 pl-4.5">
						<li>{m.device_another_scan()}</li>
						<li>{m.device_another_sign_in()}</li>
					</ol>
				</div>
			</div>
			<AddressToCopy
				address={address}
				place="devices-address"
				label={m.address_yours()}
			/>
			{opensInDesktopApp && (
				<div className="flex items-center gap-3 text-ink-quiet text-small phone:hidden">
					<OpenInDesktop address={address} className="shrink-0" />
					{m.address_in_desktop_nothing()}
				</div>
			)}
		</section>
	);
}

/** On white in the dark too, because some cameras read no other code. */
function AddressCode({ address }: { address: string }) {
	const [cells, setCells] = useState<CodeCells | null>(null);
	useEffect(() => {
		let isShown = true;
		void codeOf(address).then(
			(next) => isShown && setCells(next),
			() => {},
		);
		return () => {
			isShown = false;
		};
	}, [address]);
	return (
		<div className="light size-40 rounded-in bg-leaf p-3.5 shadow-key">
			{cells && (
				<svg
					aria-hidden
					viewBox={`0 0 ${cells.length} ${cells.length}`}
					shapeRendering="crispEdges"
					className="size-full fill-ink"
					data-testid="address-code"
				>
					<path d={pathOf(cells)} />
				</svg>
			)}
		</div>
	);
}
