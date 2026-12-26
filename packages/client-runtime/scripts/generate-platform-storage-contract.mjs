import { generateContract, schemaOf } from "./generate-contract.mjs";

await generateContract("platform-storage", {
	schema: await schemaOf("platform-storage"),
	title: "PlatformStorageContract",
	validators: {
		validatePlatformStorageRequest: {
			slug: "request",
			type: "PlatformStorageRequest",
		},
		validatePlatformStorageResponse: {
			slug: "response",
			type: "PlatformStorageResponse",
		},
	},
});
