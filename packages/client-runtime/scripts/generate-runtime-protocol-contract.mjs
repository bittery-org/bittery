import { generateContract, schemaOf } from "./generate-contract.mjs";
import { androidSurface, kotlinProtocol } from "./kotlin-protocol.mjs";
import { withAnswers, withoutMobile } from "./mobile-protocol.mjs";
import { iosSurface, swiftProtocol } from "./swift-protocol.mjs";

const whole = await schemaOf("runtime-protocol");
await generateContract("runtime-protocol", {
	schema: withoutMobile(whole),
	title: "RuntimeProtocolContract",
	more: {
		"local-origin.ts": `// Generated from the Rust Runtime.
export const LOCAL_ORIGIN = ${JSON.stringify(await schemaOf("local-origin"))};
`,
		"limits.ts": `// Generated from the Rust Runtime.
export const importLimits = ${JSON.stringify(await schemaOf("import-limits"))} as const;
`,
		"kotlin/Protocol.kt": kotlinProtocol(whole, withAnswers(androidSurface)),
		"swift/Protocol.swift": swiftProtocol(whole, withAnswers(iosSurface)),
	},
});
