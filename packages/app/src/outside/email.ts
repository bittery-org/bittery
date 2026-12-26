/** Only finds a slip. Whether the address exists shows once an email arrives there. */
export const isEmail = (text: string): boolean =>
	/^[^\s@<>]+@[^\s@<>]+\.[^\s@.<>]+$/.test(text);
