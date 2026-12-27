import { type Item, useAttempt } from "@bittery/app/for-extension";
import type { LoginForPage } from "@bittery/client-runtime/client";
import {
	errorText,
	type RuntimeVaultOption,
} from "@bittery/client-runtime/presentation";
import { useRuntimeClient } from "@bittery/client-runtime/react";
import { useI18n } from "@bittery/i18n/react";
import { Button, toast } from "@bittery/ui";
import { IconTriangleAlert } from "@bittery/ui/icons";
import { hostOf } from "@/lib/address";
import { Note, Surface } from "@/look/surface";
import { differenceOf } from "./difference";
import { openWebsite, type PageBelow } from "./page";

export function NoEncryption() {
	const { m } = useI18n();
	return (
		<Note role="alert" sign="warning" title={m.window_http_title()}>
			{m.window_http_text()}
		</Note>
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
				size="wide"
				disabled={isBusy}
				onClick={onPoint}
			>
				{m.window_point()}
			</Button>
			<Note
				sign="hint"
				title={
					hasChanged ? m.window_point_again_title() : m.window_point_title()
				}
			>
				{hasChanged ? m.window_point_again_text() : m.window_point_text()}
			</Note>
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
		<Surface
			role={isSuspicious ? "alert" : undefined}
			data-testid="similar-page"
		>
			<h2 className="mb-2 flex items-center gap-2 font-semibold text-lead leading-6 tracking-lead">
				{isSuspicious && (
					<IconTriangleAlert className="size-4.5 text-danger-ink" />
				)}
				{isSuspicious ? m.window_fake_title() : m.window_other_title()}
			</h2>
			<TwoHosts saved={hostOf(login.address)} shown={host} />
			{isSuspicious && (
				<p className="mt-2 text-ink-soft text-small">
					{m.window_fake_text({ title: login.title })}
				</p>
			)}
			<Button
				variant={isSuspicious ? "main" : "normal"}
				size="wide"
				className="mt-3.5"
				onClick={() => openWebsite(login.address)}
			>
				{m.window_real_page()}
			</Button>
		</Surface>
	);
}

/** Below each other, with what is different in red. */
function TwoHosts({ saved, shown }: { saved: string; shown: string }) {
	const { m } = useI18n();
	return (
		<dl className="grid grid-cols-[var(--spacing-label)_minmax(0,1fr)] gap-y-0.5 text-small leading-5.5 [&_dd]:font-medium [&_dd]:text-row [&_dd]:[overflow-wrap:anywhere] [&_dt]:text-ink-soft">
			<dt>{m.window_saved_for()}</dt>
			<dd>{saved}</dd>
			<dt>{m.window_shown_is()}</dt>
			<dd>
				<Difference shown={shown} saved={saved} />
			</dd>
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
		<section role="alert" data-asks="" className="px-2.5 pt-2 pb-2.5">
			<h3 className="mb-1.5 font-semibold text-value leading-6">
				{m.window_foreign_title()}
			</h3>
			<TwoHosts saved={hostOf(savedFor)} shown={hostOf(page.address)} />
			<p className="mt-2 text-ink-soft text-small">{m.window_foreign_text()}</p>
			<div className="mt-3.5 flex flex-wrap gap-2">
				<Button autoFocus onClick={onBack}>
					{m.ui_back()}
				</Button>
				<Button variant="quietDanger" disabled={isBusy} onClick={onFill}>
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
		<section className="px-2.5 pt-2">
			<h3 className="font-semibold text-value">{m.window_add_title()}</h3>
			<p className="mt-2 text-pretty text-ink-soft text-small leading-4.5 [overflow-wrap:anywhere]">
				{m.window_add_text({ title: item.title, host: hostOf(page.address) })}
			</p>
			{others > 0 && (
				<p className="mt-2 text-small leading-4.5">
					{others === 1
						? m.window_add_person({ vault: vault.name })
						: m.window_add_people({ count: others, vault: vault.name })}
				</p>
			)}
			<Button
				size="wide"
				disabled={attempt.isRunning}
				onClick={() => void add()}
				className="mt-3.5"
			>
				{m.window_add()}
			</Button>
			<Button
				variant="quiet"
				onClick={() => window.close()}
				className="mx-auto mt-1 flex"
			>
				{m.window_no()}
			</Button>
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
