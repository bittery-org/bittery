import { errorText, isCancelled } from "@bittery/client-runtime/presentation";
import { useRuntimeClient } from "@bittery/client-runtime/react";
import { useI18n } from "@bittery/i18n/react";
import { toast } from "@bittery/ui";
import { useEffect, useState } from "react";
import { useLoss } from "../frame/leaving";
import { draftOf } from "./entry/draft";
import { EntryForm } from "./entry/entry-form";
import { useEntryForm } from "./entry/use-entry-form";
import { useItemActions } from "./item-actions";
import type { Item } from "./items-provider";

/** The open card as a form. The words stay where they are, and fields appear around the values. */
export function EditView({ item }: { item: Item }) {
	const runtime = useRuntimeClient();
	const [key, setKey] = useState<string | null>(null);
	const { accountId, id: itemId, hasTotp } = item;
	useEffect(() => {
		if (!hasTotp) return;
		let isOpen = true;
		runtime.itemTotpKey({ accountId, itemId }).then(
			(key) => isOpen && setKey(key),
			// The form works without it. Core keeps the key that nobody has touched.
			() => isOpen && setKey(""),
		);
		return () => {
			isOpen = false;
		};
	}, [runtime, accountId, itemId, hasTotp]);
	if (hasTotp && key === null) return null;
	return <EditForm item={key ? { ...item, totpSecret: key } : item} />;
}

function EditForm({ item }: { item: Item }) {
	const { m } = useI18n();
	const { saveEdit, closeView } = useItemActions();
	const [start] = useState(() =>
		draftOf(item.category, item.vaultId, item, item.attachments),
	);
	const form = useEntryForm({ start, before: item });
	useLoss(
		form.isChanged
			? {
					title: m.form_leave_title(),
					text: m.form_leave_text({ title: item.title }),
					leave: m.form_leave(),
					stay: m.form_stay(),
				}
			: null,
	);
	return (
		<EntryForm
			form={form}
			testId="edit-item-form"
			onCancel={closeView}
			onSave={async (finished) => {
				try {
					await saveEdit(form.changeOf(finished), form.files);
				} catch (error) {
					if (!isCancelled(error)) toast.error(errorText(error));
				}
			}}
			className="[--form-label:var(--spacing-label)] has-[[data-slot=field-aside]]:[--form-aside:1.875rem] [&_[data-slot=field-aside]]:-mr-1.5 phone:[&_[data-slot=field-aside]]:mr-0"
		/>
	);
}
