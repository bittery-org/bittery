import type { AccountDisplayIdentity } from "../../../generated/runtime-protocol/contract";
import { deriveAccountIdentity } from "../../presentation/account-identity";
import { useRuntimeSession } from "../hooks";

/**
 * The unlocked active Account's identity — name, email, Team name and avatar, Secret Key
 * hint — from the Runtime's local `displayIdentity`. It never asks the Server, so it renders
 * offline. Every caller that shows who is signed in shares this one hook.
 */
export function useRuntimeAccountIdentity(): AccountDisplayIdentity | null {
	return deriveAccountIdentity(useRuntimeSession());
}
