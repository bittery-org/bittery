import { afterEach, expect, test } from "bun:test";
import { createRuntimeClient } from "@bittery/client-runtime/client";
import { createFakeRuntimeTransport } from "@bittery/client-runtime/testing";
import {
	MutationObserver,
	onlineManager,
	QueryClient,
} from "@tanstack/react-query";
import { act, cleanup, render, screen } from "@testing-library/react";
import { AppProviders } from "./app-providers";
import { createQueryClient } from "./query-client";

afterEach(cleanup);

test("what stands around every page does not start Core, because a stranger may have opened a link", async () => {
	const transport = createFakeRuntimeTransport();
	render(
		<AppProviders
			queryClient={new QueryClient()}
			runtimeClient={createRuntimeClient({ transport })}
		>
			A shared Item
		</AppProviders>,
	);
	await act(() => transport.settled());
	screen.getByText("A shared Item");
	expect(transport.calls).toEqual([]);
});

test("an offline Desktop still runs queries and mutations against its own Server", async () => {
	onlineManager.setOnline(false);
	const client = createQueryClient();
	try {
		const change = new MutationObserver(client, {
			mutationFn: async () => "saved",
		});
		const saved = change.mutate();
		expect(change.getCurrentResult().isPaused).toBe(false);
		expect(await saved).toBe("saved");
		const result = client.fetchQuery({
			queryKey: ["vaults"],
			queryFn: async () => 1,
		});
		expect(client.getQueryState(["vaults"])?.fetchStatus).not.toBe("paused");
		expect(await result).toBe(1);
	} finally {
		onlineManager.setOnline(true);
		client.clear();
	}
});
