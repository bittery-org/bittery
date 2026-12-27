import {
	MadeEarlier,
	Quality,
	RecipeFields,
	useItems,
	useMadePasswords,
	usePasswordMaker,
} from "@bittery/app/for-extension";
import { useRuntimeClient } from "@bittery/client-runtime/react";
import { useI18n } from "@bittery/i18n/react";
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
import { useEffect } from "react";
import { Surface } from "@/look/surface";
import { Foot, Page } from "./frame";
import { fillIn, type PageBelow } from "./page";

const PLACE = "generator";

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
	const { readAgain } = useMadePasswords();
	const { made, make } = maker;
	// biome-ignore lint/correctness/useExhaustiveDependencies: one is there from the beginning
	useEffect(() => void make(), []);
	/** Whoever takes one along finds it again here, also when it was never saved. */
	const note = async (password: string) => {
		if (accountId === null) return;
		const address = page?.address ?? null;
		const made = { accountId, password, address, waitsFor: null };
		await runtime.noteMadePassword(made);
		await readAgain();
	};
	const copy = async (password: string) => {
		try {
			await copyText(password, {
				place: PLACE,
				isSecret: true,
				announcement: m.item_copied_secret({ label: m.item_step_password() }),
			});
			await note(password);
		} catch {
			toast.error(m.copy_failed());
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
			if (
				await fillIn({
					tabId,
					origin,
					made: password,
					documentId: page.documentId,
					url: page.address,
				})
			)
				window.close();
			else toast.error(m.window_fill_nothing());
		} catch {
			toast.error(m.window_fill_nothing());
		}
	};
	return (
		<Page title={m.window_generator()} onBack={onBack}>
			<Surface className="p-3 pb-2.5">
				<div className="flex min-h-16 items-center gap-2 rounded-in bg-well py-3 pr-2.5 pl-4 shadow-well">
					<span className="min-w-0 flex-1" data-testid="made-password">
						{made && <Secret>{made.password}</Secret>}
					</span>
					<IconButton
						autoFocus
						label={m.form_password_another()}
						onClick={() => void make()}
					>
						<IconRefresh />
					</IconButton>
				</div>
				<div className="px-1">
					<div className="flex min-h-9 items-center text-small">
						{made && <Quality password={made.password} made={made} hasLength />}
					</div>
					<RecipeFields hasLines maker={maker} className="*:first:border-t-0" />
				</div>
			</Surface>
			<div className="px-7 pt-4 pb-3 text-small [--color-ink-quiet:var(--color-ink-soft)] [&_button]:text-ink-soft">
				<MadeEarlier now={made?.password ?? ""} />
			</div>
			<Foot className="flex-wrap justify-end gap-2 px-4 pt-3 pb-4">
				{canUse && (
					<Button
						variant="main"
						disabled={made === null}
						onClick={() => made && void use(made.password)}
					>
						{m.window_use_on_page()}
					</Button>
				)}
				<Button
					{...useCopied(PLACE)}
					variant={canUse ? "normal" : "main"}
					disabled={made === null}
					onClick={() => made && void copy(made.password)}
					className="group/copy"
				>
					<CopySign />
					{m.item_copy()}
				</Button>
			</Foot>
		</Page>
	);
}
