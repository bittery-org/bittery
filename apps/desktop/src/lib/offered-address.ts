import { useSyncExternalStore } from "react";

let offered: string | undefined;
const listeners = new Set<() => void>();

/** The address that somebody agreed to in a link. It stands in the field when they add an Account. */
export function offerAddress(address: string): void {
	offered = address;
	for (const listener of listeners) listener();
}

export const useOfferedAddress = (): string | undefined =>
	useSyncExternalStore(
		(listener) => {
			listeners.add(listener);
			return () => {
				listeners.delete(listener);
			};
		},
		() => offered,
	);
