/**
 * Formatters already bound to the Paraglide runtime locale.
 *
 * `createI18nFormatters` takes a locale getter so a host can supply its own;
 * every DOM host supplies the same one, and `apps/web` and `apps/desktop` had
 * byte-identical files doing it. A host that resolves the locale differently
 * would call `createI18nFormatters` from `@bittery/i18n` instead.
 */

import { getLocale } from "@bittery/i18n/paraglide/runtime";
import { createI18nFormatters } from "./formatters";

export const { formatDate, formatDateTime, formatNumber, formatCurrency } =
	// The binding, not what it holds now: a host replaces the function when it starts.
	createI18nFormatters(() => getLocale());
