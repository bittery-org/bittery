import { useRuntimeAccountIdentity } from "@bittery/client-runtime/react";
import { formatDate } from "@bittery/i18n/format/browser";
import { useI18n } from "@bittery/i18n/react";
import type { SharedItemPayload } from "@bittery/shared/types";
import { Button, Dialog, DialogPage } from "@bittery/ui";
import { IconChevronLeft, IconEye } from "@bittery/ui/icons";
import { type ComponentProps, useState } from "react";
import type { Item } from "../items/items-provider";
import { useWithCodeKey } from "../items/one-time-code";
import { ClosedLink } from "../shared-link/closed-link";
import { LinkForOne } from "../shared-link/link-for-one";
import { SharedItem } from "../shared-link/shared-item";
import { SharedLinkPage } from "../shared-link/shared-link-page";
import { SHARED_FIELDS } from "../shared-link/shared-rows";
import type { ShareTerms } from "./created-link";

/** What the other person sees depends on no more than this. */
interface Sent {
	item: Item;
	origin: string;
	terms: ShareTerms;
	/** Then the page asks for the address first. */
	isForOne: boolean;
	endsAt: Date;
}

/** Shows the page behind a link as the other person sees it. The link itself is not opened. */
export function SharePreview(sent: Sent) {
	const { m, locale, setLocale } = useI18n();
	const [isOpen, setIsOpen] = useState(false);
	const [own] = useState(locale);
	const change = (open: boolean) => {
		setIsOpen(open);
		// Whoever has tried the other language there does not want it for the app.
		if (!open && locale !== own) setLocale(own, { isStored: false });
	};
	return (
		<>
			<Button onClick={() => change(true)} data-testid="share-preview-button">
				<IconEye />
				{m.share_look()}
			</Button>
			<Dialog open={isOpen} onOpenChange={change}>
				<DialogPage aria-label={m.share_look()} data-testid="share-preview">
					<Preview {...sent} onBack={() => change(false)} />
				</DialogPage>
			</Dialog>
		</>
	);
}

function Preview({
	item,
	origin,
	terms,
	isForOne,
	endsAt,
	onBack,
}: Sent & { onBack: () => void }) {
	const { m } = useI18n();
	const me = useRuntimeAccountIdentity();
	const [isRead, setIsRead] = useState(false);
	const shared = {
		from: terms.showSenderName ? (me?.name ?? null) : null,
		opensOnce: terms.isOneTimeUse,
	};
	return (
		<SharedLinkPage
			serverUrl={origin}
			stage={isRead ? "revealed" : "gate"}
			isWide={isRead}
			back={
				<Button variant="quiet" onClick={onBack} className="-ml-3">
					<IconChevronLeft />
					{m.share_look_back()}
				</Button>
			}
		>
			{isRead ? (
				<ItemInLink
					{...shared}
					item={item}
					hasCode={terms.includeOneTimeSecret}
					until={formatDate(endsAt, { day: "numeric", month: "long" })}
				/>
			) : isForOne ? (
				<LinkForOne
					{...shared}
					onSendCode={async () => null}
					onOpen={async () => {
						setIsRead(true);
						return null;
					}}
				/>
			) : (
				<ClosedLink
					{...shared}
					isOpening={false}
					onOpen={() => setIsRead(true)}
				/>
			)}
		</SharedLinkPage>
	);
}

function ItemInLink({
	item,
	hasCode,
	...shared
}: Omit<ComponentProps<typeof SharedItem>, "item"> & {
	item: Item;
	hasCode: boolean;
}) {
	const whole = useWithCodeKey({ ...item, hasTotp: hasCode && item.hasTotp });
	return whole && <SharedItem {...shared} item={contentOf(whole, hasCode)} />;
}

/** A key of one-time codes in a field of its own, as `is_key` in `totp_link.rs` finds it. */
const KEY = /^\s*(otpauth|otpauth-migration|steam):\/\//i;

/** The same fields that Core puts into a link. */
export function contentOf(item: Item, hasCode: boolean): SharedItemPayload {
	const fields = SHARED_FIELDS.filter(
		(name) => hasCode || !name.startsWith("totp"),
	);
	const content: SharedItemPayload = {
		title: item.title,
		category: item.category,
		...Object.fromEntries(fields.map((name) => [name, item[name]])),
	};
	if (hasCode) return content;
	return {
		...content,
		customFields: content.customFields?.filter(({ value }) => !KEY.test(value)),
	};
}
