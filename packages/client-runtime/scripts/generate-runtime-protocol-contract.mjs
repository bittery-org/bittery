import { generateContract, schemaOf } from "./generate-contract.mjs";
import { androidSurface, kotlinProtocol } from "./kotlin-protocol.mjs";
import { withAnswers, withoutMobile } from "./mobile-protocol.mjs";
import { iosSurface, swiftProtocol } from "./swift-protocol.mjs";

const whole = await schemaOf("runtime-protocol");
await generateContract("runtime-protocol", {
	schema: withoutMobile(whole),
	title: "RuntimeProtocolContract",
	more: {
		"kotlin/Protocol.kt": kotlinProtocol(whole, withAnswers(androidSurface)),
		"swift/Protocol.swift": swiftProtocol(whole, withAnswers(iosSurface)),
	},
});
