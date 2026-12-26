import { formatNumber } from "@bittery/i18n/format/browser";
import { m } from "@bittery/i18n/paraglide/messages";
import type { Messages } from "../frame/messages";

/** The Server takes no larger file, and Core refuses the same before it sends one. */
const MOST_BYTES = 100 * 1024 * 1024;

const UNITS = [
	["GB", 1024 * 1024 * 1024],
	["MB", 1024 * 1024],
	["KB", 1024],
	["B", 1],
] as const;

/** The size of a file in the unit that says most. */
export function formatFileSize(bytes: number): string {
	const [unit, size] = UNITS.find(([, least]) => bytes >= least) ?? UNITS[3];
	return `${formatNumber(bytes / size, { maximumFractionDigits: 1 })} ${unit}`;
}

/** Says it at once when a chosen file is too large, and leaves the others. */
export function filesThatFit(
	files: readonly File[],
	toast: Pick<Messages, "error">,
): File[] {
	const tooLarge = files.filter(({ size }) => size > MOST_BYTES);
	if (tooLarge.length > 0)
		toast.error(
			m.file_too_large({
				name: tooLarge.map(({ name }) => name).join(", "),
				size: formatFileSize(MOST_BYTES),
			}),
		);
	return files.filter(({ size }) => size <= MOST_BYTES);
}
