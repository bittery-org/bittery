import { useI18n } from "@bittery/i18n/react";
import { Avatar, Button, Dialog, DialogPage } from "@bittery/ui";
import { IconEye, IconGlobe, IconLock } from "@bittery/ui/icons";
import { type ReactNode, useId, useRef } from "react";
import { OutsidePage } from "./outside-page";

/**
 * Any website can start the app with an address. So the name of the Server is the largest thing here, and
 * neither button is the main one: nobody should press it without reading. It lies above every other page,
 * and that one is there again afterwards.
 */
export function ServerLinkPage({
	host,
	onConnect,
	onCancel,
}: {
	/** In ASCII, so that no letter can look like another one. */
	host: string;
	onConnect: () => void;
	onCancel: () => void;
}) {
	const { m } = useI18n();
	const heading = useRef<HTMLHeadingElement>(null);
	const id = useId();
	return (
		<Dialog open onOpenChange={(open) => !open && onCancel()}>
			<DialogPage aria-labelledby={id} initialFocus={heading}>
				<OutsidePage>
					<div data-testid="server-link">
						<Avatar sign={<IconGlobe />} className="mb-4 size-11" />
						<p className="text-ink-soft">{m.desktop_link_question()}</p>
						<h1
							id={id}
							ref={heading}
							tabIndex={-1}
							className="mt-1 mb-6 font-semibold text-hero leading-[1.2] tracking-hero outline-none [overflow-wrap:anywhere]"
						>
							{host}
						</h1>
						<ul className="mb-7 grid gap-3 text-pretty text-ink-soft text-small leading-5">
							<Told sign={<IconEye />}>{m.desktop_link_read()}</Told>
							<Told sign={<IconLock />}>{m.desktop_link_nothing_yet()}</Told>
						</ul>
						<div className="grid grid-cols-2 gap-2">
							<Button size="wide" onClick={onCancel}>
								{m.cancel()}
							</Button>
							<Button size="wide" onClick={onConnect}>
								{m.desktop_link_connect()}
							</Button>
						</div>
					</div>
				</OutsidePage>
			</DialogPage>
		</Dialog>
	);
}

const Told = ({ sign, children }: { sign: ReactNode; children: ReactNode }) => (
	<li className="grid grid-cols-[auto_minmax(0,1fr)] gap-3 [&>svg]:mt-0.5 [&>svg]:size-4 [&>svg]:text-ink-quiet">
		{sign}
		<span>{children}</span>
	</li>
);
