import {
	Quality,
	RecipeFields,
	usePasswordMaker,
} from "@bittery/app/for-extension";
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
import { useI18n } from "@/providers/i18n-provider";
import { Page } from "./frame";

const PLACE = "generator";

/** A password for anything that is not a login in this browser. */
export function Generator({ onBack }: { onBack: () => void }) {
	const { m } = useI18n();
	const maker = usePasswordMaker();
	const { made, make } = maker;
	// biome-ignore lint/correctness/useExhaustiveDependencies: one is there from the beginning
	useEffect(() => void make(), []);
	const copy = async (password: string) => {
		try {
			await copyText(password, {
				place: PLACE,
				isSecret: true,
				announcement: m.item_copied_secret({ label: m.item_step_password() }),
			});
		} catch {
			toast.error(m.vaults_detail_items_copy_toast_failed());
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
			<footer className="sticky bottom-0 -mx-4 mt-auto flex justify-end border-t bg-page px-4 py-3">
				<Button
					{...useCopied(PLACE)}
					variant="main"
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
