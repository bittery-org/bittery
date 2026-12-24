import type { AuditLogEvent } from "@bittery/client-runtime/protocol";
import { formatDate } from "@bittery/i18n/format/browser";
import { useI18n } from "@bittery/i18n/react";
import { Line, Lines } from "@bittery/ui";
import { deviceOf } from "./device-of";

/** Exactly when it happened, from where, and with what. */
export function DeedCard({ events }: { events: readonly AuditLogEvent[] }) {
	const { m } = useI18n();
	return (
		<Lines aria-label={m.admin_events()}>
			{events.map(({ id, timestamp, network }) => {
				const device = deviceOf(network);
				return (
					<Line
						key={id}
						data-testid="event-moment"
						title={formatDate(new Date(timestamp), {
							dateStyle: "full",
							timeStyle: "medium",
						})}
						detail={
							<span className="flex flex-wrap gap-x-4">
								<span>
									{m.admin_where_from()}{" "}
									<span className="text-ink-soft">
										{network.fullIp ?? m.admin_unknown()}
									</span>
								</span>
								<span>
									{m.admin_with()}{" "}
									<span className="text-ink-soft">
										{device ?? m.admin_unknown()}
									</span>
								</span>
							</span>
						}
					/>
				);
			})}
		</Lines>
	);
}
