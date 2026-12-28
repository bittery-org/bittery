import { errorText } from "@bittery/client-runtime/presentation";
import {
	useRuntimeServerAddress,
	useRuntimeSetShareLinksOpen,
} from "@bittery/client-runtime/react";
import { useI18n } from "@bittery/i18n/react";
import { readServerAddress } from "@bittery/shared/server-address";
import { Avatar, Button, cn, Paper, Row, Switch } from "@bittery/ui";
import {
	IconCircleAlert,
	IconCircleCheck,
	IconLink,
	IconLock,
} from "@bittery/ui/icons";
import { useQuery } from "@tanstack/react-query";
import { useToast } from "../frame/messages";
import { isLocalServer } from "../local-server";
import { useDesktopServer, usePlatform } from "../platform";
import { AddressToCopy } from "./address-to-copy";

/** For administrators: whether strangers stay outside, the address, and the one way in without it. */
export function WhoGetsIn() {
	if (isLocalServer(usePlatform().serverUrl)) return null;
	return <ServerAccess />;
}

function ServerAccess() {
	const { m } = useI18n();
	const toast = useToast();
	const { knock, serverUrl } = usePlatform();
	const linksUnavailable = useDesktopServer();
	const check = useQuery({
		queryKey: ["door", "knock", serverUrl],
		queryFn: () => knock?.() ?? "unclear",
		// It is only true for this moment.
		refetchOnMount: "always",
		gcTime: 0,
		retry: false,
		networkMode: "always",
	});
	const read = useRuntimeServerAddress();
	const change = useRuntimeSetShareLinksOpen();
	const known = check.isFetching ? undefined : check.data;
	const said = {
		closed: {
			Sign: IconCircleCheck,
			word: m.door_closed(),
			text: m.door_closed_text(),
			look: "text-good",
		},
		open: {
			Sign: IconCircleAlert,
			word: m.door_open(),
			text: m.door_open_text(),
			look: "text-danger-ink",
		},
		unclear: {
			Sign: IconCircleAlert,
			word: m.door_unclear(),
			text: m.door_unclear_text(),
			look: "text-symbol",
		},
	};
	const now = known && said[known];
	// The Server writes its own address into Invitations.
	const official =
		read.status === "ready" ? readServerAddress(read.data.address) : null;
	const isLinkOpen = read.status === "ready" && read.data.shareLinksOpen;
	return (
		<Paper aria-label={m.door_title()} data-testid="who-gets-in">
			<Row
				id="door"
				look="tall"
				hasWideActions
				testId="door-check"
				picture={<Avatar sign={<IconLock />} />}
				title={m.door_title()}
				detail={
					<span
						role="status"
						data-knocked={known}
						className="whitespace-normal"
					>
						{now ? (
							<>
								<now.Sign
									className={cn(
										"mr-1.5 inline size-3.5 align-[-0.125rem]",
										now.look,
									)}
								/>
								<b className="font-medium text-ink">{now.word}.</b> {now.text}
							</>
						) : (
							m.door_checking()
						)}
					</span>
				}
				actions={
					<Button
						className="pointer-events-auto"
						busy={check.isFetching && m.door_checking()}
						onClick={() => void check.refetch()}
					>
						{m.door_check_again()}
					</Button>
				}
			/>
			{read.status === "ready" && (
				// Above the paper, which is drawn over whatever has no place of its own.
				<li className="relative px-inset pt-1 pb-4">
					<AddressToCopy
						address={read.data.address}
						place="admin-address"
						showCode
						label={m.address_yours()}
					/>
					<p className="mt-2.5 max-w-xl text-pretty text-ink-quiet text-small">
						{m.door_address_text()}{" "}
						{official &&
							(official.pin
								? m.door_pinned()
								: official.url.startsWith("https://")
									? m.door_unpinned()
									: m.door_http())}
					</p>
					{official && official.url !== readServerAddress(serverUrl)?.url && (
						<p
							className="mt-2.5 max-w-xl text-pretty text-ink-soft text-small"
							data-testid="other-address"
						>
							{m.door_other_address({ here: serverUrl })}
						</p>
					)}
				</li>
			)}
			{!linksUnavailable && read.status === "ready" && (
				<Row
					id="share-links"
					look="tall"
					testId="door-links"
					picture={<Avatar sign={<IconLink />} />}
					title={m.door_links()}
					detail={
						<span className="whitespace-normal">
							{isLinkOpen ? m.door_links_on() : m.door_links_off()}
						</span>
					}
					actions={
						<Switch
							aria-label={m.door_links()}
							className="pointer-events-auto"
							checked={isLinkOpen}
							disabled={change.isPending}
							onCheckedChange={(next) =>
								change.mutate(next, {
									onError: (error) => toast.error(errorText(error)),
								})
							}
						/>
					}
				/>
			)}
		</Paper>
	);
}
