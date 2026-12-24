import { formatNumber } from "@bittery/i18n/format/browser";

const UNITS = [
	["MB", 1024 * 1024],
	["KB", 1024],
	["B", 1],
] as const;

/** The size of a file in the unit that says most. */
export function formatFileSize(bytes: number): string {
	const [unit, size] = UNITS.find(([, least]) => bytes >= least) ?? UNITS[2];
	return `${formatNumber(bytes / size, { maximumFractionDigits: 1 })} ${unit}`;
}
