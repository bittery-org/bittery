/** The same widths as the variants `phone`, `columns` and `shelf` in `tokens.css`. */
const queries = {
	phone: "(width <= 44rem)",
	columns: "(width >= 50rem)",
	shelf: "(width >= 73.75rem)",
	calm: "(prefers-reduced-motion: reduce)",
} as const;

export const matches = (name: keyof typeof queries): boolean =>
	typeof matchMedia === "function" && matchMedia(queries[name]).matches;
