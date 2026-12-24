import { type createQueryClient, ServerLinkPage } from "@bittery/app";
import type { RuntimeClient } from "@bittery/client-runtime/client";
import {
	createRootRouteWithContext,
	Outlet,
	useNavigate,
} from "@tanstack/react-router";
import { useEffect, useState } from "react";
import type { ServerLink } from "@/generated/tauri-commands";
import { listenServerLink, takeServerLink } from "@/lib/native";
import { offerAddress } from "@/lib/offered-address";

export const Route = createRootRouteWithContext<{
	queryClient: ReturnType<typeof createQueryClient>;
	runtimeClient: RuntimeClient;
}>()({
	component: Root,
	// An address that does not exist leads to the start.
	notFoundComponent: () => null,
});

/** A link from a browser lies above every page until the person has answered. The page below stays. */
function Root() {
	const [link, setLink] = useState<ServerLink | null>(null);
	const navigate = useNavigate();
	useEffect(() => {
		const take = () =>
			void takeServerLink().then((next) => next && setLink(next));
		const listening = listenServerLink(take);
		take();
		return () => void listening.then((stop) => stop());
	}, []);
	return (
		<>
			<Outlet />
			{link && (
				<div className="fixed inset-0 z-50 overflow-auto" data-layer>
					<ServerLinkPage
						host={link.host}
						onCancel={() => setLink(null)}
						onConnect={() => {
							offerAddress(link.address);
							setLink(null);
							void navigate({ to: "/login", search: { isAdding: true } });
						}}
					/>
				</div>
			)}
		</>
	);
}
