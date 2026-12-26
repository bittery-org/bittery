import { formatDate } from "@bittery/i18n/format/browser";

/** "12 March": until when somebody can answer an Invitation. */
export const lastDayOf = ({ expiresAt }: { expiresAt: string }): string =>
	formatDate(expiresAt, { day: "numeric", month: "long" });
