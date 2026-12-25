import type { RuntimeFormerMember } from "@bittery/client-runtime/presentation";
import { errorText, isCancelled } from "@bittery/client-runtime/presentation";
import { useRuntimeClient } from "@bittery/client-runtime/react";
import { formatNumber } from "@bittery/i18n/format/browser";
import { useI18n } from "@bittery/i18n/react";
import {
	Button,
	CardList,
	cn,
	IconButton,
	LoadingRows,
	Paper,
	QuietPlace,
	Row,
	RowGroup,
} from "@bittery/ui";
import {
	IconChevronDown,
	IconChevronRight,
	IconCircle,
	IconCircleCheck,
} from "@bittery/ui/icons";
import { Link } from "@tanstack/react-router";
import { type ReactNode, useMemo, useState } from "react";
import { useFrame } from "../frame/frame-context";
import { useToast } from "../frame/messages";
import { ItemUnder } from "../items/item-card";
import { ItemTile } from "../items/item-tile";
import { type Item, useItems } from "../items/items-provider";
import { useOpenItem } from "../items/open-item";
import { ChangePassword } from "../security/change-password";
import type { PasswordGroup } from "../security/password-report";
import { usePasswordReport } from "../security/password-reports";
import {
	groupPasswords,
	type SeenKind,
	type SeenPassword,
} from "../team/former-member";
import { useCouldSee } from "../team/former-member-notice";
import { firstNameOf } from "../vaults/people";
import { VaultSign } from "../vaults/vault-look";
import { AsideLead, AsideTitle } from "./aside-page";

/** From here on the rest is one line for each Vault. */
const MANY = 40;

/** Which passwords somebody could see before they lost access, until each of them is changed or ticked off. */
export function FormerMemberPage({ userId }: { userId: string }) {
	const { m } = useI18n();
	const { formerMembers, state } = useItems();
	const person = formerMembers.find((each) => each.userId === userId);
	if (state === "loading") return <LoadingRows label={m.items_loading()} />;
	if (!person || person.passwords.length === 0)
		return (
			<QuietPlace
				isGood
				isPageTitle
				sign={<IconCircleCheck />}
				title={m.former_all_done()}
				actions={
					<Button size="big" render={<Link to="/team" />}>
						{m.import_to_team()}
					</Button>
				}
			>
				{person
					? m.former_all_done_text({ name: firstNameOf(person.name) })
					: m.former_all_done_nobody()}
			</QuietPlace>
		);
	return <ToDo person={person} />;
}

function ToDo({ person }: { person: RuntimeFormerMember }) {
	const { m } = useI18n();
	const { focusSearch } = useFrame();
	const { sortedVaults } = useItems();
	const { openId, open, close } = useOpenItem();
	const report = usePasswordReport();
	/** A Vault out of the rest that somebody wants to see. */
	const [shownVaultId, setShownVaultId] = useState<string | null>(null);
	const problems = useMemo(
		() =>
			new Map(
				report?.groups.flatMap((group) =>
					group.items.map(({ id }) => [id, group] as const),
				),
			),
		[report],
	);
	const { passwords, handled } = person;
	const groups = useMemo(
		() =>
			groupPasswords(
				passwords,
				({ id }) => problems.has(id),
				sortedVaults.map(({ id }) => id),
			),
		[passwords, problems, sortedVaults],
	);
	const rest = groups.find(({ kind }) => kind === "rest")?.passwords ?? [];
	const important = passwords.length - rest.length;
	const row = (password: SeenPassword) => (
		<PasswordRow
			key={password.item.id}
			password={password}
			group={problems.get(password.item.id)}
			isOpen={password.item.id === openId}
			onOpen={() =>
				password.item.id === openId ? close() : open(password.item.id)
			}
			onClose={close}
		/>
	);
	return (
		<CardList
			openId={passwords.some(({ item }) => item.id === openId) ? openId : null}
			onClose={close}
			onLeaveTop={focusSearch}
			className="relative"
		>
			<AsideTitle title={useCouldSee(person)} />
			<AsideLead>
				{important === 0
					? m.former_begin_anywhere()
					: [
							important === 1
								? m.former_begin_one()
								: m.former_begin({ count: formatNumber(important) }),
							rest.length > 0 ? m.former_rest_waits() : ".",
						].join("")}
				{handled > 0 && (
					<>
						{" "}
						<b className="font-medium text-ink">
							{m.former_done({ count: formatNumber(handled) })}
						</b>
					</>
				)}
			</AsideLead>
			{groups.map(({ kind, passwords: found }) => (
				<RowGroup
					key={kind}
					heading={
						<GroupHeading
							kind={kind}
							isOnly={groups.length === 1}
							count={found.length}
							canWait={kind === "rest" && important > 0}
						/>
					}
				>
					<Paper>
						{kind === "rest" && found.length > MANY
							? sortedVaults.flatMap((vault) => {
									const inVault = found.filter(
										({ item }) => item.vaultId === vault.id,
									);
									if (inVault.length === 0) return [];
									return [
										<Row
											key={vault.id}
											id={vault.id}
											testId="former-vault-row"
											picture={<VaultSign vault={vault} look="tile" />}
											title={vault.name}
											detail={
												inVault.length === 1
													? m.former_password_one()
													: m.former_passwords({ count: inVault.length })
											}
											actions={
												<IconChevronRight
													className={cn(
														"size-3.5 text-ink-quiet transition-transform",
														shownVaultId === vault.id && "rotate-90",
													)}
												/>
											}
											onOpen={() =>
												setShownVaultId((now) =>
													now === vault.id ? null : vault.id,
												)
											}
										/>,
										...(shownVaultId === vault.id ? inVault.map(row) : []),
									];
								})
							: found.map(row)}
					</Paper>
				</RowGroup>
			))}
			<p
				data-moves
				className="steps-back text-pretty px-inset py-5 text-ink-quiet text-small"
			>
				{m.former_moved()}
			</p>
		</CardList>
	);
}

const kindWord: Record<
	SeenKind,
	(m: ReturnType<typeof useI18n>["m"]) => string
> = {
	money: (m) => m.former_money(),
	home: (m) => m.former_home(),
	server: (m) => m.former_server(),
	domain: (m) => m.former_domain(),
	accounts: (m) => m.former_accounts(),
	code: (m) => m.former_code(),
	person: (m) => m.former_person(),
	files: (m) => m.former_files(),
	unsafe: (m) => m.former_unsafe(),
	rest: (m) => m.former_rest(),
};

function GroupHeading({
	kind,
	isOnly,
	count,
	canWait,
}: {
	kind: SeenKind;
	isOnly: boolean;
	count: number;
	canWait: boolean;
}): ReactNode {
	const { m } = useI18n();
	return (
		<span className="flex items-baseline gap-2 px-inset">
			{kind === "rest" && isOnly ? m.former_only() : kindWord[kind](m)}
			<small className="font-quiet text-ink-quiet text-small tabular-nums">
				{formatNumber(count)}
				{canWait && ` · ${m.former_can_wait()}`}
			</small>
		</span>
	);
}

function PasswordRow({
	password: { item, sameAs },
	group,
	isOpen,
	onOpen,
	onClose,
}: {
	password: SeenPassword;
	/** What is wrong with it, whoever could see it. */
	group: PasswordGroup | undefined;
	isOpen: boolean;
	onOpen: () => void;
	onClose: () => void;
}) {
	const { m } = useI18n();
	const { names, vaultById } = useItems();
	const tickOff = useTickOff();
	const vault = vaultById.get(item.vaultId)?.name;
	const title = item.title || m.untitled();
	const twin =
		sameAs ??
		(group?.problem === "reused"
			? group.items.find(({ id }) => id !== item.id)
			: undefined);
	const danger = twin
		? m.former_same_as({ title: twin.title })
		: group?.problem === "leaked"
			? m.security_in_leak()
			: group && m.security_guessable();
	return (
		<Row
			id={item.id}
			testId="former-password-row"
			picture={<ItemTile item={item} />}
			title={
				<>
					{title}
					{vault && !isOpen && (
						<span className="font-normal text-ink-quiet phone:hidden">
							{" "}
							{m.trash_in({ vault })}
						</span>
					)}
				</>
			}
			titleText={title}
			detail={
				<>
					<span className={cn("phone:hidden", danger && "text-danger-ink")}>
						{danger ?? names.detail(item)}
					</span>
					{/* The phone has no room for the Vault beside the name. */}
					<span className="hidden phone:inline">
						{names.hasTwinInVault(item) ? names.detail(item) : vault}
					</span>
				</>
			}
			actions={
				<span className="relative flex items-center gap-1">
					<IconButton
						label={m.former_tick({ title })}
						onClick={() => void tickOff(item)}
						className="group/tick text-ink-quiet phone:size-11"
						data-testid="former-tick"
					>
						<IconCircle className="group-hover/tick:hidden group-focus-visible/tick:hidden" />
						<IconCircleCheck className="hidden group-hover/tick:block group-focus-visible/tick:block" />
					</IconButton>
					<span className="pointer-events-none flex items-center gap-2 font-medium text-ink-soft text-small transition-colors group-hover/row:text-ink">
						{m.security_change_it()}
						<IconChevronDown className="size-3.5 text-ink-quiet" />
					</span>
				</span>
			}
			onOpen={onOpen}
			card={
				isOpen
					? {
							under: <ItemUnder item={item} />,
							content: <ChangePassword item={item} onSaved={onClose} />,
							onClose,
							testId: "change-password-card",
						}
					: null
			}
		/>
	);
}

/** Somebody took care of it in another way. It can come back, so nobody is asked. */
function useTickOff() {
	const { m } = useI18n();
	const toast = useToast();
	const runtime = useRuntimeClient();
	const note = async ({ accountId, id }: Item, isHandled: boolean) => {
		try {
			await runtime.notePasswordHandled(accountId, id, isHandled);
			return true;
		} catch (error) {
			if (!isCancelled(error)) toast.error(errorText(error));
			return false;
		}
	};
	return async (item: Item) => {
		if (!(await note(item, true))) return;
		toast(m.former_ticked({ title: item.title || m.untitled() }), {
			action: { label: m.undo(), onClick: () => void note(item, false) },
		});
	};
}
