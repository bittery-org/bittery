import { afterEach, expect, test } from "bun:test";
import type { ApiClient } from "@bittery/api-contract";
import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { act, cleanup, renderHook } from "@testing-library/react";
import type { ReactNode } from "react";
import { useServerSendsMail } from "./use-server-meta";

afterEach(cleanup);

test("whether a Server sends emails is asked of each Server", async () => {
	const queryClient = new QueryClient({
		defaultOptions: { queries: { staleTime: 60_000 } },
	});
	const wrapper = ({ children }: { children: ReactNode }) => (
		<QueryClientProvider client={queryClient}>{children}</QueryClientProvider>
	);
	const settled = () => act(() => new Promise((done) => setTimeout(done, 10)));
	const server = (capabilities: string[]) => () =>
		({ meta: { get: async () => ({ capabilities }) } }) as unknown as ApiClient;
	const { result, rerender } = renderHook(
		({ api, url }) => useServerSendsMail(api, url),
		{ wrapper, initialProps: { api: server(["mail"]), url: "https://a.test" } },
	);
	await settled();
	expect(result.current).toBe(true);
	rerender({ api: server([]), url: "https://b.test" });
	expect(result.current).toBeUndefined();
	await settled();
	expect(result.current).toBe(false);
});
