import {
	Quality,
	RecipeFields,
	useItems,
	usePasswordMaker,
} from "@bittery/app/for-extension";
import type { MadePassword } from "@bittery/client-runtime/client";
import { useRuntimeClient } from "@bittery/client-runtime/react";
import {
	Button,
	CopySign,
	copyText,
	IconButton,
	Secret,
	toast,
	useCopied,
} from "@bittery/ui";
import { IconRefresh } from "@bittery/ui/icons";
import { useCallback, useEffect, useState } from "react";
import { useI18n } from "@/providers/i18n-provider";
import { Heading, Page, Sheet } from "./frame";
import { fillIn, hostOf, type PageBelow } from "./page";

const PLACE = "generator";
const MOST_BEFORE = 3;

/** A password for anything that is not a login in this browser. */
export function Generator({
	page,
	onBack,
}: {
	page: PageBelow | null;
	onBack: () => void;
}) {
	const { m } = useI18n();
	const { accountId } = useItems();
	const runtime = useRuntimeClient();
	const maker = usePasswordMaker();
	const [before, setBefore] = useState<readonly MadePassword[]>([]);
	const { made, make } = maker;
	const look = useCallback(async () => {
		if (accountId === null) return;
		const found = await runtime.madePasswords(accountId).catch(() => []);
		setBefore(found.slice(0, MOST_BEFORE));
	}, [runtime, accountId]);
	// biome-ignore lint/correctness/useExhaustiveDependencies: one is there from the beginning
	useEffect(() => void make(), []);
	useEffect(() => void look(), [look]);
	/** Whoever takes one along finds it again here, also when it was never saved. */
	const note = async (password: string, known?: MadePassword) => {
		if (accountId === null) return;
		await runtime.noteMadePassword({
			accountId,
			password,
			address: known ? null : (page?.address ?? null),
			waitsFor: known?.waitsFor ?? null,
		});
		await look();
	};
	const copy = async (password: string, known?: MadePassword) => {
		try {
			await copyText(password, {
				place: known ? `${PLACE}:${known.usedAt}` : PLACE,
				isSecret: true,
				announcement: m.item_copied_secret({ label: m.item_step_password() }),
			});
			await note(password, known);
		} catch {
			toast.error(m.vaults_detail_items_copy_toast_failed());
		}
	};
	const canUse = page?.takesNew && page.hasEncryption;
	const use = async (password: string) => {
		if (page === null) return;
		try {
			// First, so that nobody is left without it.
			await note(password);
			const { tabId, address } = page;
			const { origin } = new URL(address);
			if (await fillIn({ tabId, origin, made: password })) window.close();
			else toast.error(m.window_fill_nothing());
		} catch {
			toast.error(m.window_fill_nothing());
		}
	};
	return (
		<Page title={m.window_generator()} onBack={onBack}>
			<div className="flex min-h-24 items-center gap-2 rounded-box bg-paper py-3 pr-2 pl-4 shadow-paper">
				<span className="min-w-0 flex-1" data-testid="made-password">
					{made && <Secret>{made.password}</Secret>}
				</span>
				<IconButton
					autoFocus
					label={m.form_password_another()}
					onClick={() => void make()}
					className="text-ink-quiet"
				>
					<IconRefresh />
				</IconButton>
			</div>
			<div className="min-h-8 px-4 pt-2 text-small">
				{made && <Quality password={made.password} made={made} hasLength />}
			</div>
			<RecipeFields maker={maker} className="mt-2 px-4" />
			{before.length > 0 && (
				<>
					<Heading>{m.window_made_before()}</Heading>
					<Sheet>
						{before.map((known) => (
							<Before
								key={known.usedAt}
								known={known}
								onCopy={() => void copy(known.password, known)}
							/>
						))}
					</Sheet>
				</>
			)}
			<footer className="sticky bottom-0 -mx-4 mt-auto flex justify-end gap-1.5 border-t bg-page px-4 py-3">
				{canUse && (
					<Button
						variant="main"
						size="big"
						disabled={made === null}
						onClick={() => made && void use(made.password)}
					>
						{m.window_use_on_page()}
					</Button>
				)}
				<Button
					{...useCopied(PLACE)}
					variant={canUse ? "normal" : "main"}
					size="big"
					disabled={made === null}
					onClick={() => made && void copy(made.password)}
					className="group/copy"
				>
					<CopySign />
					{m.item_copy()}
				</Button>
			</footer>
		</Page>
	);
}

function Before({
	known: { password, website, usedAt },
	onCopy,
}: {
	known: MadePassword;
	onCopy: () => void;
}) {
	const { m } = useI18n();
	return (
		<li className="not-first:border-t">
			<button
				type="button"
				{...useCopied(`${PLACE}:${usedAt}`)}
				title={m.item_copy()}
				onClick={onCopy}
				className="group/copy flex min-h-11 w-full items-center gap-3 px-3 text-left hover:bg-hover"
			>
				<span className="min-w-0 flex-1 truncate">
					<Secret className="text-small">{password}</Secret>
				</span>
				{website && (
					<span className="max-w-36 truncate text-ink-soft text-small">
						{hostOf(website)}
					</span>
				)}
				<CopySign />
			</button>
		</li>
	);
}
