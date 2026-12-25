import { generateContract, schemaOf } from "./generate-contract.mjs";
import { androidSurface, kotlinProtocol } from "./kotlin-protocol.mjs";
import { withAnswers, withoutMobile } from "./mobile-protocol.mjs";
import { iosSurface, swiftProtocol } from "./swift-protocol.mjs";

const whole = await schemaOf("runtime-protocol");
await generateContract("runtime-protocol", {
	schema: withoutMobile(whole),
	title: "RuntimeProtocolContract",
	validators: {
		validateRuntimeRequest: { slug: "request", type: "RuntimeRequest" },
		validateRuntimeOutcome: { slug: "outcome", type: "RuntimeOutcome" },
		validateObservationRequest: {
			slug: "observation",
			type: "ObservationRequest",
		},
		validateRuntimeProjection: {
			slug: "projection",
			type: "RuntimeProjection",
		},
	},
	more: {
		"kotlin/Protocol.kt": kotlinProtocol(whole, withAnswers(androidSurface)),
		"swift/Protocol.swift": swiftProtocol(whole, withAnswers(iosSurface)),
	},
});
