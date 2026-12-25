import { type Item, useAttempt } from "@bittery/app/for-extension";
import type { LoginForPage } from "@bittery/client-runtime/client";
import {
	errorText,
	type RuntimeVaultOption,
} from "@bittery/client-runtime/presentation";
import { useRuntimeClient } from "@bittery/client-runtime/react";
import { Button, toast } from "@bittery/ui";
import { IconCircleAlert, IconTriangleAlert } from "@bittery/ui/icons";
import { hostOf } from "@/lib/address";
import { useI18n } from "@/providers/i18n-provider";
import { differenceOf } from "./difference";
import { openWebsite, type PageBelow } from "./page";

export function NoEncryption() {
	const { m } = useI18n();
	return (
		<div
			role="alert"
			className="mb-2.5 flex gap-2.5 rounded-in bg-quiet px-3 py-2.5 text-small"
		>
			<IconTriangleAlert className="mt-0.5 size-4 shrink-0 text-symbol" />
			<div>
				<b className="font-medium">{m.window_http_title()}</b>
				<p className="text-ink-soft">{m.window_http_text()}</p>
			</div>
		</div>
	);
}

/** Somebody shows them once, and in this browser it works by itself from then on. */
export function UnclearFields({
	hasChanged,
	isSuggested,
	isBusy,
	onPoint,
}: {
	hasChanged: boolean;
	isSuggested: boolean;
	isBusy: boolean;
	onPoint: () => void;
}) {
	const { m } = useI18n();
	return (
		<>
			<Button
				variant={isSuggested ? "main" : "normal"}
				size="big"
				disabled={isBusy}
				onClick={onPoint}
				className="mb-2 w-full"
			>
				{m.window_point()}
			</Button>
			<div className="mb-2.5 flex gap-2.5 rounded-in bg-quiet px-3 py-2.5 text-small">
				<IconCircleAlert className="mt-0.5 size-4 shrink-0 text-symbol" />
				<div>
					<b className="font-medium">
						{hasChanged ? m.window_point_again_title() : m.window_point_title()}
					</b>
					<p className="text-ink-soft">
						{hasChanged ? m.window_point_again_text() : m.window_point_text()}
					</p>
				</div>
			</div>
		</>
	);
}

/** Bittery cannot know whether it is a fake. Both addresses stand below each other. */
export function SimilarPage({
	login,
	isSuspicious,
	host,
}: {
	login: LoginForPage;
	isSuspicious: boolean;
	host: string;
}) {
	const { m } = useI18n();
	return (
		<section
			role={isSuspicious ? "alert" : undefined}
			data-testid="similar-page"
			className="mt-1 rounded-box bg-paper p-3 shadow-paper dark:bg-key dark:shadow-key"
		>
			<h2 className="flex items-center gap-2 font-semibold text-value">
				{isSuspicious && (
					<IconTriangleAlert className="size-4.5 text-danger-ink" />
				)}
				{isSuspicious ? m.window_fake_title() : m.window_other_title()}
			</h2>
			<TwoHosts saved={hostOf(login.address)} shown={host} />
			{isSuspicious && (
				<p className="mt-1 text-ink-soft text-small">
					{m.window_fake_text({ title: login.title })}
				</p>
			)}
			<Button
				variant={isSuspicious ? "main" : "normal"}
				size="big"
				className="mt-2.5"
				onClick={() => openWebsite(login.address)}
			>
				{m.window_real_page()}
			</Button>
		</section>
	);
}

/** Below each other, with what is different in red. */
function TwoHosts({ saved, shown }: { saved: string; shown: string }) {
	const { m } = useI18n();
	const line = "grid grid-cols-[6.5rem_minmax(0,1fr)] text-small leading-6";
	return (
		<dl className="mt-2 [&_dd]:font-medium [&_dd]:[overflow-wrap:anywhere] [&_dt]:text-ink-soft">
			<div className={line}>
				<dt>{m.window_saved_for()}</dt>
				<dd>{saved}</dd>
			</div>
			<div className={line}>
				<dt>{m.window_shown_is()}</dt>
				<dd>
					<Difference shown={shown} saved={saved} />
				</dd>
			</div>
		</dl>
	);
}

/** Before a Login goes into a page that it was not saved for. */
export function ForeignPage({
	savedFor,
	page,
	isBusy,
	onBack,
	onFill,
}: {
	savedFor: string;
	page: PageBelow;
	isBusy: boolean;
	onBack: () => void;
	onFill: () => void;
}) {
	const { m } = useI18n();
	return (
		<section role="alert" className="px-3 pt-1 pb-3">
			<h3 className="font-semibold text-value">{m.window_foreign_title()}</h3>
			<TwoHosts saved={hostOf(savedFor)} shown={hostOf(page.address)} />
			<p className="mt-1 text-ink-soft text-small">{m.window_foreign_text()}</p>
			<div className="mt-3 flex justify-end gap-1.5">
				<Button size="big" autoFocus onClick={onBack}>
					{m.ui_back()}
				</Button>
				<Button
					variant="quietDanger"
					size="big"
					disabled={isBusy}
					onClick={onFill}
				>
					{m.window_foreign_fill()}
				</Button>
			</div>
		</section>
	);
}

/** It counts for everybody who sees the Login, so the question names how many that are. */
export function AddAddress({
	item,
	page,
	vault,
}: {
	item: Item;
	page: PageBelow;
	vault: RuntimeVaultOption;
}) {
	const { m } = useI18n();
	const runtime = useRuntimeClient();
	const attempt = useAttempt();
	const others = vault.members.filter(({ isYou }) => !isYou).length;
	const add = () =>
		attempt.run(async () => {
			try {
				await runtime.setLoginAddress({
					accountId: item.accountId,
					itemId: item.id,
					address: page.address,
					belongs: true,
				});
				window.close();
			} catch (error) {
				toast.error(errorText(error));
			}
		});
	return (
		<section className="px-3 pt-1 pb-3">
			<h3 className="font-semibold text-value">{m.window_add_title()}</h3>
			<p className="mt-1 text-pretty text-ink-soft text-small [overflow-wrap:anywhere]">
				{m.window_add_text({ title: item.title, host: hostOf(page.address) })}
			</p>
			{others > 0 && (
				<p className="mt-1.5 text-small">
					{others === 1
						? m.window_add_person({ vault: vault.name })
						: m.window_add_people({ count: others, vault: vault.name })}
				</p>
			)}
			<div className="mt-3 flex justify-end gap-1.5">
				<Button variant="quiet" size="big" onClick={() => window.close()}>
					{m.window_no()}
				</Button>
				<Button
					size="big"
					disabled={attempt.isRunning}
					onClick={() => void add()}
				>
					{m.window_add()}
				</Button>
			</div>
		</section>
	);
}

function Difference({ shown, saved }: { shown: string; saved: string }) {
	const [before, other, after] = differenceOf(shown, saved);
	return (
		<>
			{before}
			<mark className="bg-transparent text-danger-ink">{other}</mark>
			{after}
		</>
	);
}
