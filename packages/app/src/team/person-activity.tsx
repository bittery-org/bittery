import type { TeamMemberAccess } from "@bittery/client-runtime/protocol";
import { useI18n } from "@bittery/i18n/react";
import { Line, Lines } from "@bittery/ui";
import { IconLaptop, IconLink } from "@bittery/ui/icons";
import { lastUsed, nameOfDevice } from "../settings/devices";
import { openedWord, validityOf } from "../sharing/share-moment";
import { Foldable } from "./foldable";

type Access = TeamMemberAccess;

/** Where somebody is signed in and which links they have open. Only to look at. */
export function PersonActivity({ devices, shareLinks }: Access) {
	const { m } = useI18n();
	const latest = [...devices].sort(
		(a, b) => Date.parse(b.lastActiveAt) - Date.parse(a.lastActiveAt),
	);
	const [last] = latest;
	const open = shareLinks.filter(
		({ status, isExpired }) => status === "active" && !isExpired,
	);
	return (
		<>
			<Foldable
				label={m.devices()}
				testId="person-devices"
				summary={
					!last
						? m.person_no_device()
						: latest.length === 1
							? m.person_one_device({ when: lastUsed(last) })
							: m.person_devices({
									count: latest.length,
									when: lastUsed(last),
								})
				}
			>
				{latest.length > 0 && (
					<Lines aria-label={m.devices()}>
						{latest.map((device) => (
							<Line
								key={device.id}
								picture={<IconLaptop />}
								title={nameOfDevice(device)}
								detail={m.device_last({ when: lastUsed(device) })}
							/>
						))}
					</Lines>
				)}
			</Foldable>
			<Foldable
				label={m.person_links()}
				testId="person-links"
				summary={
					open.length === 0
						? m.person_no_link()
						: open.length === 1
							? m.person_one_link()
							: m.person_link_count({ count: open.length })
				}
			>
				{open.length > 0 && (
					<Lines aria-label={m.person_links()}>
						{open.map((link) => (
							<Line
								key={link.id}
								picture={<IconLink />}
								title={m.person_link()}
								detail={[validityOf(link), openedWord(link.accessCount)].join(
									", ",
								)}
							/>
						))}
					</Lines>
				)}
			</Foldable>
		</>
	);
}
