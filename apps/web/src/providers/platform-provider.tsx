/**
 * Web Platform Provider
 *
 * Configures the PlatformProvider for the web app with:
 * - Web storage adapter and encrypted item cache
 * - The WASM-worker `CryptoPort` and the `VaultCrypto` built over it
 * - The inert Sync capability: Web runs no Sync loop, the Runtime owns Sync ownership
 */

import { PlatformProvider } from "@bittery/core/hooks";
import type { ReactNode } from "react";
import { crypto } from "@/lib/crypto";
import { itemCache, storage } from "@/lib/storage";
import { vaultCrypto } from "@/lib/vault-runtime";
import { useAccountRuntime } from "./account-runtime-provider";
import { useTransitionalSync } from "./transitional-sync-provider";

/**
 * Props for WebPlatformProvider
 */
interface WebPlatformProviderProps {
	children: ReactNode;
}

/**
 * Web-specific PlatformProvider wrapper
 *
 * Provides storage, crypto and the inert Sync capability to the shared hooks the
 * transitional flows still use. Must be rendered inside TransitionalSyncProvider.
 */
export function WebPlatformProvider({ children }: WebPlatformProviderProps) {
	const sync = useTransitionalSync();
	const { manager, vaultRuntime } = useAccountRuntime();

	return (
		<PlatformProvider
			storage={storage}
			itemCache={itemCache}
			crypto={crypto}
			vaultCrypto={vaultCrypto}
			vaultRuntime={vaultRuntime}
			accountManager={manager}
			sync={sync}
		>
			{children}
		</PlatformProvider>
	);
}
