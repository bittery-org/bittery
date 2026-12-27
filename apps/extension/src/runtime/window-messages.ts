import type {
	BrowserLogin,
	PasskeyChoice,
	SavePlace,
} from "@bittery/client-runtime/protocol";
import type { State } from "./app-link";

type Named<T> = T & { label?: string | null };
export type Login = Named<BrowserLogin> & { accountId: string };
export type PromptView =
	| {
			type: "passkey";
			origin: string;
			creating: boolean;
			verify: boolean;
			choices: Named<PasskeyChoice>[];
	  }
	| {
			type: "save";
			origin: string;
			userName: string;
			places: Named<SavePlace>[];
	  };
export type View =
	| PromptView
	| { type: "missing" }
	| { type: "connect"; asking?: "asking" | "declined" }
	| { type: "locked" }
	| { type: "ready"; origin?: string; logins: Login[] }
	| { type: "busy" | "failed" | "saveFailed" | "close" | "changed" };
export type Screen = { view: View; version: string; colors: State["colors"] };
export type Choice = { version: string } & (
	| { type: "connect" | "lock" | "unlock" | "retry" | "dismiss" | "browser" }
	| { type: "fill" | "choose"; index: number }
);
