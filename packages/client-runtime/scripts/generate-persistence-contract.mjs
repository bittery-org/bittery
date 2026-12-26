import { generateContract, schemaOf } from "./generate-contract.mjs";

await generateContract("persistence", {
	schema: await schemaOf("persistence"),
	title: "ReplicaPersistenceContract",
	validators: {
		validateReplicaPersistenceRequest: {
			slug: "request",
			type: "ReplicaPersistenceRequest",
		},
		validateReplicaPersistenceResponse: {
			slug: "response",
			type: "ReplicaPersistenceResponse",
		},
	},
});
