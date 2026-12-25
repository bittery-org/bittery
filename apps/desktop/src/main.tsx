import "./styles.css";
import {
	AppProviders,
	createQueryClient,
	routerOptions,
	setHostSaveFile,
} from "@bittery/app";
import { keepCurrent, reportActivity } from "@bittery/app/keep-current";
import {
	createRuntimeClient,
	createWebActiveAccountStorage,
	type RuntimeClient,
} from "@bittery/client-runtime/client";
import { setHostClipboard, Toaster } from "@bittery/ui";
import { createRouter, RouterProvider } from "@tanstack/react-router";
import { ThemeProvider } from "next-themes";
import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import { BrowserAsks } from "./lib/browser-question";
import { TellBrowsers } from "./lib/browsers";
import { copyToClipboard, listenAway, saveFile } from "./lib/native";
import { connectDesktopRuntime } from "./lib/runtime-transport";
import { makeTopDragWindow } from "./lib/window";
import { routeTree } from "./routeTree.gen";

const queryClient = createQueryClient();

const createDesktopRouter = (runtimeClient: RuntimeClient) =>
	createRouter({
		...routerOptions,
		routeTree,
		context: { queryClient, runtimeClient },
	});

declare module "@tanstack/react-router" {
	interface Register {
		router: ReturnType<typeof createDesktopRouter>;
	}
}

async function start() {
	// The Tauri process keeps a secret out of histories and clears it, also in the background.
	setHostClipboard(copyToClipboard);
	setHostSaveFile(saveFile);
	makeTopDragWindow();

	// The Runtime lives in the Tauri process. This page is attached to it until it closes.
	const runtimeClient = createRuntimeClient({
		transport: await connectDesktopRuntime(),
		activeAccount: createWebActiveAccountStorage(localStorage),
	});
	// Never closed, so that a route can ask for the session before React mounts.
	runtimeClient.session().subscribe(() => undefined);
	keepCurrent(runtimeClient, { onAway: listenAway });
	reportActivity(runtimeClient);

	createRoot(document.getElementById("root") as HTMLElement).render(
		<StrictMode>
			<ThemeProvider
				attribute="class"
				defaultTheme="system"
				enableSystem
				disableTransitionOnChange
			>
				<AppProviders queryClient={queryClient} runtimeClient={runtimeClient}>
					<TellBrowsers />
					<BrowserAsks />
					<RouterProvider router={createDesktopRouter(runtimeClient)} />
				</AppProviders>
				<Toaster />
			</ThemeProvider>
		</StrictMode>,
	);
}

void start();
