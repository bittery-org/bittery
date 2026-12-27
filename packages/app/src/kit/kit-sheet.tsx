import type { EmergencyKit } from "@bittery/client-runtime/client";
import { useI18n } from "@bittery/i18n/react";
import { cn, LogoSign } from "@bittery/ui";
import { Fragment, type ReactNode } from "react";
import { useAccountServer } from "../outside/account-server";
import { KitCode } from "./kit-code";
import { addressOnKit, serverOnKit } from "./server-on-kit";

export type KeyName = "secretKey" | "recoveryKey";

/** The sheet as it lies in the drawer. It is paper, so it is white in the dark too. */
function Sheet({
	owner,
	kit,
	isShort = false,
	children,
}: {
	owner?: string;
	/** Without one it is only a picture of a kit. */
	kit?: EmergencyKit;
	/** On the phone the keys come first, there is not much room. */
	isShort?: boolean;
	children: ReactNode;
}) {
	const { m } = useI18n();
	const { url } = useAccountServer();
	return (
		<div className="w-76 -rotate-2 rounded-in shadow-leaf">
			<div className="light rounded-in bg-leaf px-5.5 pt-6 pb-5.5 text-ink phone:pb-8.5">
				<p className="flex items-center gap-2.5 text-[1.125rem] tracking-[-0.015em]">
					<LogoSign className="h-6 w-auto text-brand" />
					<b className="font-semibold">{m.kit()}</b>
				</p>
				<p
					className={cn(
						"mt-3.5 mb-4 grid text-[0.75rem] text-ink-soft leading-4.5 [overflow-wrap:anywhere]",
						isShort && "phone:invisible phone:my-0 phone:h-3",
					)}
				>
					{owner && owner !== kit?.email && <span>{owner}</span>}
					{kit && <span>{kit.email}</span>}
					<span>{kit ? addressOnKit(kit.serverUrl) : serverOnKit(url)}</span>
				</p>
				{children}
				<div
					aria-hidden
					className="mt-3.5 grid grid-cols-[3.75rem_1fr] gap-3.5 phone:hidden"
				>
					<KitCode kit={kit} className="size-15" />
					<HandWritten />
				</div>
			</div>
		</div>
	);
}

/** Room for what somebody writes on it by hand. */
const HandWritten = () => (
	<div className="grid content-evenly">
		{["w-full", "w-full", "w-[55%]"].map((width, line) => (
			<i
				// biome-ignore lint/suspicious/noArrayIndexKey: a line is nothing but its place
				key={line}
				className={cn("h-1 rounded-full bg-ink/13", width)}
			/>
		))}
	</div>
);

function KeyOnSheet({
	name,
	look = "plain",
	children,
}: {
	name: KeyName;
	look?: "plain" | "asked" | "other";
	children: ReactNode;
}) {
	const { m } = useI18n();
	const isSecretKey = name === "secretKey";
	return (
		<div
			className={cn(
				"-mx-2.5 mb-1.5 rounded-in p-2.5 text-[0.75rem]",
				look === "asked" && "bg-brand/13 shadow-ring",
				look === "other" && "opacity-40",
				// The phone shows only the top of the sheet, and the asked key has to be on it.
				look === "other" &&
					isSecretKey &&
					"phone:py-1 phone:[&>:not(b)]:hidden",
			)}
		>
			<b className="block font-semibold">
				{isSecretKey ? m.kit_secret_key() : m.kit_recovery_key()}
			</b>
			{children}
			<small className="block text-[0.6875rem] text-ink-soft">
				{isSecretKey ? m.kit_secret_key_use() : m.kit_recovery_key_use()}
			</small>
		</div>
	);
}

const keyLook =
	"my-0.75 block font-medium font-mono text-[0.8125rem] leading-5 [font-feature-settings:'zero']";

/** Shows where the key stands that somebody has to type. The other one steps back. */
export function KitPicture({
	asked,
	begins,
}: {
	asked: KeyName;
	/** The start of the key, if the Server knows it: whoever has two kits sees which one it is. */
	begins?: string | null;
}) {
	const dots = (prefix: string) => `${prefix}-••••••-••••••-…`;
	return (
		<div aria-hidden data-asked={asked}>
			<Sheet isShort>
				{(["secretKey", "recoveryKey"] as const).map((name) => (
					<KeyOnSheet
						key={name}
						name={name}
						look={name === asked ? "asked" : "other"}
					>
						<span className={keyLook}>
							{name === "recoveryKey"
								? dots("R1")
								: begins
									? `${begins}-••••••-…`
									: dots("A3")}
						</span>
					</KeyOnSheet>
				))}
			</Sheet>
		</div>
	);
}

/** The real one, the only time it is shown. */
export function KitSheet({ kit, owner }: { kit: EmergencyKit; owner: string }) {
	const { m } = useI18n();
	return (
		<section aria-label={m.kit()}>
			<Sheet owner={owner} kit={kit} isShort>
				{(["secretKey", "recoveryKey"] as const).map((name) => (
					<KeyOnSheet key={name} name={name}>
						<PrintedKey testId={`kit-${name}`} className={keyLook}>
							{kit[name] ?? ""}
						</PrintedKey>
					</KeyOnSheet>
				))}
			</Sheet>
		</section>
	);
}

/** In its groups. It breaks only between them, and one click marks all of it. */
export function PrintedKey({
	children,
	testId,
	className,
}: {
	children: string;
	testId: string;
	className?: string;
}) {
	const groups = children.split("-");
	return (
		<span
			data-testid={testId}
			className={cn("select-all text-balance", className)}
		>
			{groups.map((group, at) => (
				// biome-ignore lint/suspicious/noArrayIndexKey: a group is nothing but its place in the key
				<Fragment key={at}>
					<span className="whitespace-nowrap">
						{group}
						{at < groups.length - 1 && (
							<i className="px-0.5 text-ink-soft not-italic">-</i>
						)}
					</span>
					<wbr />
				</Fragment>
			))}
		</span>
	);
}
