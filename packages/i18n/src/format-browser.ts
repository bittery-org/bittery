/** Dates and numbers in the language that is chosen now. It is asked each time, because a host sets it later. */

import { getLocale } from "@bittery/i18n/paraglide/runtime";

export const formatDate = (
	value: Date | string | number,
	options?: Intl.DateTimeFormatOptions,
): string =>
	new Intl.DateTimeFormat(getLocale(), options).format(new Date(value));

export const formatNumber = (
	value: number,
	options?: Intl.NumberFormatOptions,
): string => new Intl.NumberFormat(getLocale(), options).format(value);
