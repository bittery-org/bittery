import { type UseMutationResult, useMutation } from "@tanstack/react-query";
import type {
	ItemsProjection,
	OperationsProjection,
	TravelModeProjection,
	WritableVaultCatalogProjection,
} from "../../generated/runtime-protocol/contract";
import {
	type CreateVaultInput,
	IDLE_SNAPSHOT,
	LOADING_SESSION,
	type RuntimeSessionSnapshot,
	type RuntimeSnapshot,
	type RuntimeVaultCreationAccepted,
} from "../client";
import { useRuntimeClient } from "./context";
import { useRuntimeStore } from "./use-runtime-store";

/**
 * The Items of one Account, or an idle snapshot while the host has no Account. A pure
 * derivation of {@link useRuntimeStore}: it opens nothing, decides nothing, and the
 * registry below it shares one observation between every caller.
 */
export function useRuntimeItems(
	accountId: string | null | undefined,
): RuntimeSnapshot<ItemsProjection> {
	const client = useRuntimeClient();
	return useRuntimeStore(
		accountId == null ? null : client.items(accountId),
		IDLE_SNAPSHOT as RuntimeSnapshot<ItemsProjection>,
	);
}

/** The Vaults that the open Account shows now, or `null` as long as nobody knows. */
export function useShownVaultIds(): readonly string[] | null {
	const { state, accountId } = useRuntimeSession();
	const items = useRuntimeItems(state === "unlocked" ? accountId : null);
	return items.state === "ready"
		? items.value.vaults.map(({ vaultId }) => vaultId)
		: null;
}

/** The Vaults of every open Account that take Items. `isNeeded` keeps a closed list from asking. */
export function useRuntimeWritableVaults(
	isNeeded: boolean,
): RuntimeSnapshot<WritableVaultCatalogProjection> {
	const client = useRuntimeClient();
	return useRuntimeStore(
		isNeeded ? client.writableVaults() : null,
		IDLE_SNAPSHOT as RuntimeSnapshot<WritableVaultCatalogProjection>,
	);
}

/** Whether Travel mode is on for an Account. Only the setting itself says so. */
export function useRuntimeTravelMode(
	accountId: string | null | undefined,
): RuntimeSnapshot<TravelModeProjection> {
	const client = useRuntimeClient();
	return useRuntimeStore(
		accountId == null ? null : client.travelMode(accountId),
		IDLE_SNAPSHOT as RuntimeSnapshot<TravelModeProjection>,
	);
}

/**
 * The Device session: which Account the host is pointing at and how far it is open. One
 * Device-wide observation stands behind every caller, so it survives sign-in, sign-out,
 * lock, and Account switch without a teardown.
 */
export function useRuntimeSession(): RuntimeSessionSnapshot {
	const client = useRuntimeClient();
	return useRuntimeStore(client.session(), LOADING_SESSION);
}

/** Accepts durable Vault creation; component lifetime does not own the accepted work. */
export function useCreateVault(): UseMutationResult<
	RuntimeVaultCreationAccepted,
	Error,
	CreateVaultInput
> {
	const client = useRuntimeClient();
	return useMutation({
		mutationFn: (input: CreateVaultInput) => client.createVault(input),
	});
}

export function useRuntimeOperations(
	accountId: string | null | undefined,
): RuntimeSnapshot<OperationsProjection> {
	const client = useRuntimeClient();
	return useRuntimeStore(
		accountId == null ? null : client.operations(accountId),
		IDLE_SNAPSHOT as RuntimeSnapshot<OperationsProjection>,
	);
}
