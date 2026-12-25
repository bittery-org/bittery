import { readFile } from "node:fs/promises";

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
			const definition = { ...schema.$defs[name] };
			const { oneOf, properties } = definition;
			if (oneOf) definition.oneOf = oneOf.filter((one) => !one["x-mobile"]);
			if (properties)
				definition.properties = Object.fromEntries(
					Object.entries(properties).filter(([, one]) => !one["x-mobile"]),
				);
			kept.set(name, definition);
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

const answers = JSON.parse(
	await readFile(new URL("answers.json", import.meta.url), "utf8"),
);

/**
 * What an app asks, together with every answer that can come to it. Nobody has to name them, and so nobody
 * forgets one. A test in Core compares the table with what the Runtime really answers.
 */
export function withAnswers(surface, table = answers) {
	const answersTo = (request) => {
		if (!table[request]) throw new Error(`answers.json has no "${request}"`);
		return table[request];
	};
	return {
		...surface,
		RuntimeResponse: [
			...new Set(surface.RuntimeRequest.flatMap(answersTo)),
		].sort(),
	};
}
