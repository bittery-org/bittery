/** What stays on this computer needs none. */
export function hasEncryption(address: string): boolean {
	const { protocol, hostname } = new URL(address);
	return (
		protocol === "https:" ||
		hostname === "localhost" ||
		hostname.endsWith(".localhost")
	);
}

/** With its port, if that is not the usual one. At home it says which service of a computer is meant. */
export function hostOf(address: string): string {
	try {
		return new URL(address.includes("://") ? address : `https://${address}`)
			.host;
	} catch {
		return address;
	}
}
