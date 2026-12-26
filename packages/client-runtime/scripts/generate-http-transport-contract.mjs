import { generateContract, schemaOf } from "./generate-contract.mjs";

await generateContract("http-transport", {
	schema: await schemaOf("http-transport"),
	title: "HttpTransportContract",
	formats: ["uint8", "uint16", "uint32"],
	validators: {
		validateHttpRequestJson: { slug: "request", type: "HttpRequest" },
		validateHttpResponseJson: { slug: "response", type: "HttpResponse" },
		validateHttpStreamCommandJson: {
			slug: "stream-command",
			type: "HttpStreamCommand",
		},
		validateHttpStreamResponseJson: {
			slug: "stream-response",
			type: "HttpStreamResponse",
		},
	},
});
