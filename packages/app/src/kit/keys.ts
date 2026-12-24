/** The two keys of the Emergency Kit, as they are printed. Core says whether one is right. */
export interface KeyKind {
	prefix: string;
	groups: readonly number[];
}

export const SECRET_KEY: KeyKind = {
	prefix: "A3-",
	groups: [2, 6, 6, 5, 5, 5],
};
export const RECOVERY_KEY: KeyKind = {
	prefix: "R1-",
	groups: [2, 6, 6, 5, 5, 5, 5, 5],
};

export const isComplete = (key: string, { groups }: KeyKind): boolean =>
	key.split("-").every((group, at) => group.length === groups[at]) &&
	key.split("-").length === groups.length;

/** Finds a typing error before anything is sent: only these signs are ever printed. */
export const hasOnlyKeySigns = (key: string, { prefix }: KeyKind): boolean =>
	/^[A-Z2-7-]*$/.test(key.slice(prefix.length));
