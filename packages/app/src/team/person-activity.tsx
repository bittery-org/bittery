import type { TeamMemberAccess } from "@bittery/client-runtime/protocol";
import { useI18n } from "@bittery/i18n/react";
import { FieldGroup, Line, Lines } from "@bittery/ui";
import {
	IconChevronDown,
	IconFolder,
	IconLaptop,
	IconLink,
} from "@bittery/ui/icons";
import { type ReactNode, useState } from "react";
import { lastUsed, nameOfDevice } from "../settings/devices";
import { openedWord, validityOf } from "../sharing/share-moment";
import { vaultRoleName } from "../vaults/member-role";

type Access = TeamMemberAccess;

/** Vaults of this person that whoever looks here cannot open. The Server knows no more than their names. */
export function HiddenVaults({ vaults }: { vaults: Access["vaults"] }) {
	const { m } = useI18n();
	return vaults.map(({ id, name, role }) => (
		<Line
			key={id}
			data-testid="person-hidden-vault"
			picture={<IconFolder />}
			title={
				<>
					{name}{" "}
					<span className="text-ink-quiet text-small">
						{m.person_vault_hidden()}
					</span>
				</>
			}
			end={
				<span className="text-ink-quiet text-small">
					{vaultRoleName[role](m)}
				</span>
			}
		/>
	));
}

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
				{latest.map((device) => (
					<Line
						key={device.id}
						picture={<IconLaptop />}
						title={nameOfDevice(device)}
						detail={m.device_last({ when: lastUsed(device) })}
					/>
				))}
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
				{open.map((link) => (
					<Line
						key={link.id}
						picture={<IconLink />}
						title={m.person_link()}
						detail={[validityOf(link), openedWord(link.accessCount)].join(", ")}
					/>
				))}
			</Foldable>
		</>
	);
}

/** One quiet line that says enough for most, and opens if there is more. */
function Foldable({
	label,
	summary,
	testId,
	children,
}: {
	label: string;
	summary: string;
	testId: string;
	children: ReactNode[];
}) {
	const [isOpen, setIsOpen] = useState(false);
	return (
		<FieldGroup label={label} hasLines>
			<div className="min-w-0 flex-1 pl-inset phone:pl-0" data-testid={testId}>
				{children.length === 0 ? (
					<p className="flex h-9 items-center text-ink-quiet">{summary}</p>
				) : (
					<button
						type="button"
						aria-expanded={isOpen}
						onClick={() => setIsOpen(!isOpen)}
						className="flex h-9 items-center gap-1.5 rounded-in text-ink-soft transition-colors hover:text-ink phone:h-11 [&_svg]:size-3.5 [&_svg]:transition-transform aria-expanded:[&_svg]:rotate-180"
					>
						{summary}
						<IconChevronDown />
					</button>
				)}
				{isOpen && <Lines aria-label={label}>{children}</Lines>}
			</div>
		</FieldGroup>
	);
}
