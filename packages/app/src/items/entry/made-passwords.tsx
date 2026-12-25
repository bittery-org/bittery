import type { MadePassword } from "@bittery/client-runtime/client";
import {
	useRuntimeClient,
	useRuntimeSession,
} from "@bittery/client-runtime/react";
import { useI18n } from "@bittery/i18n/react";
import { getDomainFromUrl } from "@bittery/shared/favicon";
import { CopySign, copyText, Secret, useCopied } from "@bittery/ui";
import { useQuery, useQueryClient } from "@tanstack/react-query";
import { useToast } from "../../frame/messages";
import type { Item } from "../items-provider";

const KEY = ["made-passwords"] as const;
const SHOWN = 3;

/** The passwords that Bittery made lately, the last one first. Core keeps them on this Device. */
export function useMadePasswords() {
	const runtime = useRuntimeClient();
	const queries = useQueryClient();
	const session = useRuntimeSession();
	const accountId = session.state === "unlocked" ? session.accountId : null;
	const { data: made = [] } = useQuery({
		queryKey: [...KEY, accountId],
		queryFn: ({ signal }) =>
			accountId ? runtime.madePasswords(accountId, { signal }) : [],
		enabled: accountId !== null,
		// They are secret, so nothing of them stays behind when the page is gone.
		gcTime: 0,
		staleTime: 0,
		networkMode: "always",
		// Nobody has asked for them, and everything goes on without them.
		meta: { showsOwnError: true },
	});
	const readAgain = () => queries.invalidateQueries({ queryKey: KEY });
	return {
		made,
		/** What a website may have already as the password of this Item, while Bittery has the old one. */
		waitingFor: ({ id }: Item): string | undefined =>
			made.find(({ waitsFor }) => waitsFor === id)?.password,
		readAgain,
		/** Somebody takes the password along and sets it on the website of this Item. */
		takeAlong: async (item: Item, password: string) => {
			// Whoever closes the card right after the copy has to hear that it waits.
			await queries.cancelQueries({ queryKey: KEY });
			const usedAt = new Date().toISOString();
			const taken = { password, usedAt, website: null, waitsFor: item.id };
			queries.setQueryData<readonly MadePassword[]>(
				[...KEY, accountId],
				(made = []) => [taken, ...made],
			);
			await runtime.noteMadePassword({
				accountId: item.accountId,
				password,
				address: item.url ?? null,
				waitsFor: item.id,
			});
			await readAgain();
		},
	};
}

/** For somebody whose website refused the last one, or who has lost what they set there. */
export function MadeEarlier({ now }: { now: string }) {
	const { m } = useI18n();
	const earlier = useMadePasswords()
		.made.filter(({ password }) => password !== now)
		.slice(0, SHOWN);
	if (earlier.length === 0) return null;
	return (
		<section aria-label={m.form_password_earlier()} data-testid="made-earlier">
			<h3 className="mb-1 text-ink-quiet">{m.form_password_earlier()}</h3>
			<ul className="-mx-2">
				{earlier.map((each) => (
					<li key={each.password}>
						<Earlier {...each} />
					</li>
				))}
			</ul>
		</section>
	);
}

function Earlier({ password, usedAt, website }: MadePassword) {
	const { m } = useI18n();
	const toast = useToast();
	const place = `made:${usedAt}`;
	const copy = async () => {
		try {
			await copyText(password, {
				place,
				isSecret: true,
				announcement: m.item_copied_secret({ label: m.item_step_password() }),
			});
		} catch {
			toast.error(m.vaults_detail_items_copy_toast_failed());
		}
	};
	return (
		<button
			{...useCopied(place)}
			type="button"
			title={m.item_copy()}
			onClick={() => void copy()}
			className="group/copy flex min-h-9 w-full items-center gap-3 rounded-in px-2 text-left hover:bg-hover phone:min-h-11"
		>
			<Secret className="min-w-0 flex-1 truncate text-ink text-small">
				{password}
			</Secret>
			{website && (
				<span className="max-w-[40%] truncate text-ink-quiet">
					{getDomainFromUrl(website)}
				</span>
			)}
			<CopySign />
		</button>
	);
}
