/** After this many days the Server deletes what is in the Trash (`server/jobs/sql.rs`). */
const KEPT_DAYS = 90;
const DAY_MS = 86_400_000;

const wholeDays = (deletedAt: string, now: number) =>
	(now - new Date(deletedAt).getTime()) / DAY_MS;

/** How long an Item has been in the Trash, in whole days. */
export const daysInTrash = (deletedAt: string | null, now = Date.now()) =>
	deletedAt ? Math.max(0, Math.floor(wholeDays(deletedAt, now))) : 0;

/** How many days somebody still has to bring it back. */
export const daysLeft = (deletedAt: string | null, now = Date.now()) =>
	deletedAt
		? Math.max(0, Math.ceil(KEPT_DAYS - wholeDays(deletedAt, now)))
		: KEPT_DAYS;
