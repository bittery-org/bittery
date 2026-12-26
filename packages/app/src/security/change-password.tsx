import type { PasswordRecipe } from "@bittery/client-runtime/client";
import { errorText, isCancelled } from "@bittery/client-runtime/presentation";
import { useRuntimeClient } from "@bittery/client-runtime/react";
import { useI18n } from "@bittery/i18n/react";
import { Button, CopyButton, cn, Secret } from "@bittery/ui";
import { IconArrowUpRight, IconCheck } from "@bittery/ui/icons";
import { type ReactNode, useState } from "react";
import { useToast } from "../frame/messages";
import { placeOf, useCopy } from "../items/copying";
import { useMadePasswords } from "../items/entry/made-passwords";
import { useItemActions } from "../items/item-actions";
import { type Item, useItems } from "../items/items-provider";
import { stepLabel, stepsOf } from "../items/steps";
import { websiteOf } from "../items/website";
import { useWhoSaw } from "../team/former-member";
import { firstNameOf, hostOf, peopleWord } from "../vaults/people";
import { alike } from "./password-report";
import { useGroupOf } from "./password-reports";

type Characters = Extract<PasswordRecipe, { type: "characters" }>;

const STRONG: Characters = {
	type: "characters",
	length: 16,
	digits: true,
	symbols: true,
};
/** For a website that does not take the strong one. */
const PLAIN: Characters = { ...STRONG, length: 12, symbols: false };

/** From a bad password to a good one: sign in there, set the new one there, save it here. */
export function ChangePassword({
	item,
	onSaved,
}: {
	item: Item;
	onSaved: () => void;
}) {
	const { m } = useI18n();
	const { items, vaultById } = useItems();
	const { canWrite } = useItemActions();
	const others = alike(item, items);
	const vault = vaultById.get(item.vaultId);
	const host = vault && hostOf(vault);
	return (
		<div className="grid gap-2 phone:gap-2.5">
			<p className="mb-1 max-w-xl text-pretty text-ink-soft">
				<Why item={item} others={others} />
			</p>
			{canWrite(item) ? (
				<>
					<OldAccess item={item} />
					<Steps item={item} others={others} onSaved={onSaved} />
				</>
			) : (
				<p className="mb-1 max-w-xl text-pretty">
					{host
						? m.change_not_yours_ask({ person: host })
						: m.change_not_yours()}
				</p>
			)}
		</div>
	);
}

function Why({ item, others }: { item: Item; others: readonly Item[] }) {
	const { m } = useI18n();
	const group = useGroupOf(item);
	const former = useWhoSaw(item);
	const isWeak = group?.problem === "weak" || group?.isAlsoWeak;
	const titles = peopleWord(
		others.map(({ title }) => title),
		3,
	);
	// The worst alone is reason enough.
	if (group?.problem === "leaked") return m.change_why_leaked();
	if (!group && former)
		return m.change_why_seen({ name: firstNameOf(former.name) });
	return [
		isWeak && m.change_why_weak(),
		others.length > 0 && m.change_why_reused({ titles }),
		!isWeak &&
			others.length > 0 &&
			(others.length === 1 ? m.change_why_one() : m.change_why_many()),
	]
		.filter(Boolean)
		.join(" ");
}

/** What the website asks for before it lets somebody set a new password. */
function OldAccess({ item }: { item: Item }) {
	const { m } = useI18n();
	const { copyStep } = useCopy();
	return (
		<div className="mb-1.5 flex flex-wrap items-center gap-x-1 text-ink-quiet text-small">
			<span className="mr-1.5 phone:w-full">{m.change_to_sign_in()}</span>
			{stepsOf(item).map((step) => {
				const label = stepLabel(step.name);
				return (
					<CopyButton
						key={step.name}
						place={placeOf(item, step.name)}
						variant="quiet"
						title={[m.item_copy_step({ label }), step.keys]
							.filter(Boolean)
							.join("  ")}
						onClick={() => void copyStep(item, step)}
						className="max-w-full text-ink-soft phone:h-11"
					>
						{step.name === "password"
							? m.change_old_password()
							: (!step.isSecret && step.value) || label}
					</CopyButton>
				);
			})}
		</div>
	);
}

type StepState = "next" | "now" | "held" | "past";

function Steps({
	item,
	others,
	onSaved,
}: {
	item: Item;
	others: readonly Item[];
	onSaved: () => void;
}) {
	const { m } = useI18n();
	const toast = useToast();
	const runtime = useRuntimeClient();
	const { copyValue } = useCopy();
	const { changePassword } = useItemActions();
	const group = useGroupOf(item);
	const { waitingFor, takeAlong, readAgain } = useMadePasswords();
	const taken = waitingFor(item);
	const [made, setMade] = useState<string | null>(null);
	const [copied, setCopied] = useState<string | null>(null);
	const [isSaving, setIsSaving] = useState(false);
	const password = made ?? taken;
	const isPlain = password?.length === PLAIN.length;
	const isTaken = password === taken || password === copied;
	const step = !password ? 1 : isTaken ? 3 : 2;
	const website = websiteOf(item);

	const make = async (recipe: PasswordRecipe): Promise<boolean> => {
		try {
			const answer = await runtime.makePassword(recipe);
			setMade(answer.password);
			return true;
		} catch (error) {
			if (!isCancelled(error)) toast.error(errorText(error));
			return false;
		}
	};
	const makeOther = async () => {
		const recipe = isPlain ? STRONG : PLAIN;
		if (!(await make(recipe))) return;
		const count = recipe.length;
		toast(
			recipe.symbols
				? m.change_other_made({ count })
				: m.change_other_made_plain({ count }),
		);
	};
	const noteTaken = async (password: string) => {
		setCopied(password);
		try {
			await takeAlong(item, password);
		} catch (error) {
			if (!isCancelled(error)) toast.error(errorText(error));
		}
	};
	const save = async () => {
		if (!password) return;
		setIsSaving(true);
		const isSaved = await changePassword(item, password);
		// Otherwise the page would still say that it waits.
		if (isSaved) await readAgain();
		setIsSaving(false);
		if (!isSaved) return;
		onSaved();
		const [other, ...more] = others;
		toast(
			!other
				? m.change_saved()
				: more.length > 0
					? m.change_saved_others({ count: others.length })
					: group?.isAlsoWeak
						? m.change_saved_other({ title: other.title })
						: m.change_saved_both({ title: other.title }),
		);
	};

	return (
		<ol className="-mx-inset grid gap-0.5 phone:mx-0">
			<Step
				number={1}
				state={step === 1 ? "now" : "past"}
				actions={
					<Button
						variant="main"
						data-first-focus=""
						render={
							website ? (
								// biome-ignore lint/a11y/useAnchorContent: the button gives it its words
								<a
									href={website.href}
									target="_blank"
									rel="noreferrer noopener"
								/>
							) : undefined
						}
						onClick={() => void make(STRONG)}
					>
						{website && <IconArrowUpRight />}
						{website ? m.change_open_website() : m.change_go_on()}
					</Button>
				}
			>
				{website
					? m.change_sign_in_at({ website: website.name })
					: m.change_sign_in_there()}
			</Step>
			<Step
				number={2}
				state={step === 1 ? "next" : step === 2 ? "now" : "held"}
				actions={
					password && (
						<CopyButton
							place={placeOf(item, "new-password")}
							variant={step === 2 ? "main" : "quiet"}
							data-first-focus={step === 2 ? "" : undefined}
							onClick={async () => {
								const isCopied = await copyValue(
									item,
									password,
									m.change_new_password(),
									placeOf(item, "new-password"),
									true,
								);
								if (isCopied) await noteTaken(password);
							}}
						>
							{m.change_copy_new()}
						</CopyButton>
					)
				}
			>
				{m.change_set_there()}
				{password && <Secret className="mt-0.5 block">{password}</Secret>}
			</Step>
			<Step
				number={3}
				state={step === 3 ? "now" : "next"}
				actions={
					<>
						<Button variant="quiet" onClick={() => void makeOther()}>
							{m.change_other()}
						</Button>
						<Button
							variant="main"
							data-first-focus=""
							busy={isSaving && m.form_saving()}
							onClick={() => void save()}
							data-testid="save-new-password"
						>
							{m.change_save_here()}
						</Button>
					</>
				}
			>
				{step < 3
					? m.change_then_save()
					: website
						? m.change_accepted_there()
						: m.change_worked()}
			</Step>
		</ol>
	);
}

function Step({
	number,
	state,
	actions,
	children,
}: {
	number: number;
	state: StepState;
	/** Only there while it is this step's turn. */
	actions: ReactNode;
	children: ReactNode;
}) {
	const isOpen = state === "now" || state === "held";
	return (
		<li
			aria-current={state === "now" ? "step" : undefined}
			className={cn(
				"grid min-h-13 grid-cols-[1.375rem_minmax(0,1fr)_auto] items-center gap-3 rounded-in py-2 pr-3 pl-inset text-ink-quiet phone:grid-cols-[1.375rem_minmax(0,1fr)]",
				state === "now" && "bg-well font-medium text-ink shadow-well",
				state === "held" && "text-ink-soft",
			)}
		>
			<span
				className={cn(
					"grid size-5.5 place-items-center rounded-full font-strong text-tiny tabular-nums [&_svg]:size-3.25 [&_svg]:stroke-[2.5]",
					state === "now"
						? "bg-ink text-page"
						: "shadow-[inset_0_0_0_1px_var(--color-line-strong)]",
					state === "past" && "text-good",
				)}
			>
				{state === "past" ? <IconCheck /> : number}
			</span>
			<div>{children}</div>
			{isOpen && (
				<div className="flex gap-1 phone:col-span-full phone:flex-wrap phone:*:h-11 phone:*:flex-1">
					{actions}
				</div>
			)}
		</li>
	);
}
