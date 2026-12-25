import { afterEach, expect, test } from "bun:test";
import { createRuntimeClient } from "@bittery/client-runtime/client";
import { createFakeRuntimeTransport } from "@bittery/client-runtime/testing";
import { QueryClient } from "@tanstack/react-query";
import { act, cleanup, render, screen } from "@testing-library/react";
import { AppProviders } from "./app-providers";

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
