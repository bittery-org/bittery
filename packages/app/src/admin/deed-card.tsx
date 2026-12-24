import type { AuditLogEvent } from "@bittery/client-runtime/protocol";
import { formatDate } from "@bittery/i18n/format/browser";
import { useI18n } from "@bittery/i18n/react";
import { Line, Lines } from "@bittery/ui";
import { deviceOf } from "./device-of";

/** Exactly when it happened, and from where and with what as far as the Server knows. */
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
							(network.fullIp || device) && (
								<span className="flex flex-wrap gap-x-4">
									{network.fullIp && (
										<span>
											{m.admin_where_from()}{" "}
											<span className="text-ink-soft">{network.fullIp}</span>
										</span>
									)}
									{device && (
										<span>
											{m.admin_with()}{" "}
											<span className="text-ink-soft">{device}</span>
										</span>
									)}
								</span>
							)
						}
					/>
				);
			})}
		</Lines>
	);
}
