/**
 * The protocol without what only the native apps ask for. Core marks those shapes with `x-mobile`, and a
 * build without its `mobile` feature does not know them.
 */
export const withoutMobile = (schema) => ({
	...schema,
	$defs: Object.fromEntries(
		Object.entries(schema.$defs).map(([name, { oneOf, ...definition }]) => [
			name,
			oneOf
				? { ...definition, oneOf: oneOf.filter((one) => !one["x-mobile"]) }
				: definition,
		]),
	),
});
