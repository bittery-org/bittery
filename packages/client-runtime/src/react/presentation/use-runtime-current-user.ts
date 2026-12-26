import type { RuntimeCurrentUser } from "../../client";
import {
	CURRENT_USER_RESOURCE,
	readCurrentUser,
} from "../../presentation/current-user";
import type { ServerReadState } from "../../presentation/server-read";
import { useRuntimeServerRead } from "./use-runtime-server-read";

/**
 * The signed-in User's Server-only fields (role, Recovery Key status). Online-only: an
 * unreachable Server is `offline`, and a caller gating on it treats that as unavailable.
 * Identity itself comes from {@link useRuntimeAccountIdentity}, never from here.
 */
export function useRuntimeCurrentUser(): ServerReadState<RuntimeCurrentUser> {
	return useRuntimeServerRead(CURRENT_USER_RESOURCE, readCurrentUser);
}
