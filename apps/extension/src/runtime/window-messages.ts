import type { SavePlace } from "@bittery/client-runtime/protocol";
import type { State } from "./app-link";

type Named<T> = T & { label?: string | null };
type Destination = Named<Omit<SavePlace, "guard" | "vaultId">> & {
	existing: boolean;
};
export type PromptView = {
	type: "passkey";
	origin: string;
	creating: boolean;
	verify: boolean;
	choices: Destination[];
};
export type View =
	| PromptView
	| { type: "missing" }
	| { type: "connect"; asking?: "asking" | "declined" }
	| { type: "locked" }
	| { type: "ready"; epoch: string; asking?: "asking" | "declined" }
	| { type: "busy" | "failed" | "close" | "changed" };
export type Screen = { view: View; version: string; colors: State["colors"] };
export type Choice = { version: string } & (
	| {
			type:
				| "connect"
				| "open"
				| "lock"
				| "unlock"
				| "retry"
				| "dismiss"
				| "browser";
	  }
	| { type: "choose"; index: number }
);
