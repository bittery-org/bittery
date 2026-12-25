/**
 * The protocol without what only the native apps ask for. Core marks those shapes with `x-mobile`, and a
 * build without its `mobile` feature does not know them. What nobody else uses goes with them.
 */
export function withoutMobile(schema) {
	const kept = new Map();
	const keep = (value) => {
		for (const [, name] of JSON.stringify(value).matchAll(
			/"#\/\$defs\/(\w+)"/g,
		)) {
			if (kept.has(name)) continue;
			const { oneOf, ...definition } = schema.$defs[name];
			kept.set(
				name,
				oneOf
					? { ...definition, oneOf: oneOf.filter((one) => !one["x-mobile"]) }
					: definition,
			);
			keep(kept.get(name));
		}
	};
	keep(schema.properties);
	return {
		...schema,
		$defs: Object.fromEntries(
			Object.keys(schema.$defs)
				.filter((name) => kept.has(name))
				.map((name) => [name, kept.get(name)]),
		),
	};
}
