/** The one constructor that ships. A test names only the executors it is about. */
export const webRuntime = (
	bindings,
	{
		replica = async () => '{"type":"loaded","head":null,"rows":[]}',
		platform = async (requestJson) =>
			JSON.parse(requestJson).type === "get"
				? '{"type":"value","value":null}'
				: '{"type":"done"}',
		http = async () => '{"type":"networkFailure"}',
	} = {},
) =>
	bindings.WebClientRuntime.withConfiguredHost(
		replica,
		platform,
		http,
		() => undefined,
		{},
		"binding-test",
		"web",
		"1.0.0",
	);

/** Sends a request that comes with no file and gets none. */
export const send = async (runtime, requestId, request) =>
	JSON.parse(
		await runtime.request_json(requestId, JSON.stringify(request), undefined, {
			finish: () => undefined,
			discard: () => undefined,
		}),
	);
