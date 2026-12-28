import {
	AUDIT_LOG_PAGE_SIZE,
	canLoadMoreAuditEvents,
	deriveAuditLogQuery,
	serverReadKey,
	TEAM_ADMIN_SERVER_READS,
} from "@bittery/client-runtime/presentation";
import {
	useRuntimeAuditLog,
	useRuntimeTeamAdmin,
} from "@bittery/client-runtime/react";
import { useI18n } from "@bittery/i18n/react";
import {
	Avatar,
	Button,
	CardList,
	Chooser,
	LoadingRows,
	Menu,
	MenuChoice,
	MenuContent,
	MenuTrigger,
	QuietPlace,
} from "@bittery/ui";
import { IconChevronDown, IconHistory } from "@bittery/ui/icons";
import { useQueryClient } from "@tanstack/react-query";
import { useState } from "react";
import { WhoGetsIn } from "../door/who-gets-in";
import { useFrame } from "../frame/frame-context";
import { useOpenCard } from "../frame/open-card";
import { AsideLead, AsideTitle } from "../pages/aside-page";
import { ServerProblem } from "../pages/server-problem";
import { firstNameOf } from "../vaults/people";
import { BackupRow } from "./backup-row";
import { Events } from "./events";
import { MailRow } from "./mail-row";

const EVERYBODY = "all";

/** What somebody looks for. Each is one question to the Server. */
const KINDS = [
	"all",
	"failure",
	"auth",
	"team",
	"vault",
	"item",
	"share",
] as const;
type Kind = (typeof KINDS)[number];

/** The filters stand beside the heading of the first day. Without one they need a line of their own. */
const belowFilters = "pt-11 phone:pt-0";

/** Who did what and when, and whether this Server can send emails. */
export function AdminPage() {
	const { m } = useI18n();
	const [person, setPerson] = useState(EVERYBODY);
	const [kind, setKind] = useState<Kind>("all");
	const [limit, setLimit] = useState(AUDIT_LOG_PAGE_SIZE);
	const team = useRuntimeTeamAdmin();
	const people = team.status === "ready" ? team.data.members : [];
	// Whoever has left the Team is no filter any more.
	const chosen = people.find(({ userId }) => userId === person);
	const log = useRuntimeAuditLog(
		deriveAuditLogQuery(
			{
				actionGroup: kind === "failure" ? "all" : kind,
				result: kind === "failure" ? "failure" : "all",
				actorUserId: chosen?.userId ?? EVERYBODY,
				search: "",
				from: null,
				to: null,
			},
			limit,
		),
	);
	const kindName: Record<Kind, string> = {
		all: m.admin_all_events(),
		failure: m.admin_failed_only(),
		auth: m.admin_only_sign_ins(),
		team: m.admin_only_team(),
		vault: m.admin_only_vaults(),
		item: m.admin_only_items(),
		share: m.admin_only_links(),
	};
	const { openId, close } = useOpenCard("event");
	const { focusSearch } = useFrame();
	const queryClient = useQueryClient();
	return (
		<>
			<AsideTitle title={m.admin_title()} />
			<AsideLead>{m.admin_lead()}</AsideLead>
			<div className="grid gap-3">
				<WhoGetsIn />
				<MailRow />
				<BackupRow />
			</div>
			<div className="mt-5 -mb-10 relative z-5 flex h-10 items-center justify-end gap-1 pointer-events-none *:pointer-events-auto phone:mb-0">
				<Chooser
					title={m.admin_all_people()}
					ask={m.admin_find_person()}
					options={[
						{ value: EVERYBODY, label: m.admin_all_people() },
						...people.map(({ userId, name }) => ({
							value: userId,
							label: name,
							sign: <Avatar name={name} className="size-6 text-[0.5625rem]" />,
						})),
					]}
					value={chosen?.userId ?? EVERYBODY}
					onChoose={(next) => {
						setPerson(next);
						setLimit(AUDIT_LOG_PAGE_SIZE);
					}}
					trigger={
						<FilterButton>
							{chosen ? firstNameOf(chosen.name) : m.admin_all_people()}
						</FilterButton>
					}
				/>
				<Menu>
					<MenuTrigger render={<FilterButton>{kindName[kind]}</FilterButton>} />
					<MenuContent>
						<MenuChoice
							value={kind}
							onChange={(next) => {
								setKind(next);
								setLimit(AUDIT_LOG_PAGE_SIZE);
							}}
							options={KINDS.map((value) => ({
								value,
								label: kindName[value],
							}))}
						/>
					</MenuContent>
				</Menu>
			</div>
			{log.status === "offline" || log.status === "failed" ? (
				<div className={belowFilters}>
					<ServerProblem
						isOffline={log.status === "offline"}
						onRetry={() =>
							void queryClient.invalidateQueries({
								queryKey: serverReadKey(TEAM_ADMIN_SERVER_READS.auditLog),
							})
						}
					/>
				</div>
			) : log.status !== "ready" ? (
				<div className={belowFilters}>
					<LoadingRows label={m.admin_loading()} />
				</div>
			) : log.data.events.length === 0 ? (
				<div className={belowFilters}>
					<QuietPlace sign={<IconHistory />}>{m.admin_nothing()}</QuietPlace>
				</div>
			) : (
				<>
					<CardList
						openId={openId}
						onClose={close}
						onLeaveTop={focusSearch}
						className="relative"
					>
						<Events events={log.data.events} people={people} />
					</CardList>
					{canLoadMoreAuditEvents(log.data, limit) && (
						<div className="flex justify-center py-4">
							<Button
								busy={log.fetching && m.admin_loading()}
								onClick={() => setLimit(limit + AUDIT_LOG_PAGE_SIZE)}
							>
								{m.admin_more()}
							</Button>
						</div>
					)}
				</>
			)}
		</>
	);
}

function FilterButton({
	children,
	...props
}: Parameters<typeof Button>[0] & { children: string }) {
	return (
		<Button
			variant="quiet"
			className="h-7 px-2.5 font-quiet text-ink-quiet phone:h-10"
			{...props}
		>
			{children}
			<IconChevronDown className="size-3.5" />
		</Button>
	);
}
