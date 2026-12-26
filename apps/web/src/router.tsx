// First, before anything reads the address bar.
import "./lib/door";
import { AppProviders, createQueryClient, routerOptions } from "@bittery/app";
import { createRouter as createTanStackRouter } from "@tanstack/react-router";
import { runtimeClient } from "./lib/runtime";
import { routeTree } from "./routeTree.gen";
import "./index.css";

export const queryClient = createQueryClient();

export const getRouter = () => {
	const router = createTanStackRouter({
		...routerOptions,
		routeTree,
		context: { queryClient },
		defaultNotFoundComponent: () => <div>Not Found</div>,
		Wrap: ({ children }) => (
			<AppProviders queryClient={queryClient} runtimeClient={runtimeClient}>
				{children}
			</AppProviders>
		),
	});
	return router;
};

declare module "@tanstack/react-router" {
	interface Register {
		router: ReturnType<typeof getRouter>;
	}
}
