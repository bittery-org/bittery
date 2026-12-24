/** The secret part of the address of both Servers of a run. */
export const E2E_DOOR_KEY = "e2ee-2ee2-e2ee-2ee2-e2ee";

/** A browser that has opened the whole address, and one that never was here. */
export const KNOWS_THE_ADDRESS = {
	cookies: [
		{
			name: "__Host-bittery-door",
			value: E2E_DOOR_KEY,
			domain: "localhost",
			path: "/",
			expires: -1,
			httpOnly: true,
			secure: true,
			sameSite: "Lax" as const,
		},
	],
	origins: [],
};
export const STRANGER = { cookies: [], origins: [] };
