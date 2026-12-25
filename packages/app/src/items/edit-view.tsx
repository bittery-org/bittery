import { useI18n } from "@bittery/i18n/react";
import { useState } from "react";
import { useLoss } from "../frame/leaving";
import { draftOf } from "./entry/draft";
import { EntryForm } from "./entry/entry-form";
import { useEntryForm } from "./entry/use-entry-form";
import { useItemActions } from "./item-actions";
import type { Item } from "./items-provider";
import { useWithCodeKey } from "./one-time-code";

/** The open card as a form. The words stay where they are, and fields appear around the values. */
export function EditView({ item }: { item: Item }) {
	const whole = useWithCodeKey(item);
	return whole && <EditForm item={whole} />;
}

function EditForm({ item }: { item: Item }) {
	const { m } = useI18n();
	const { saveEdit, closeView } = useItemActions();
	const [start] = useState(() =>
		draftOf(item.category, item.vaultId, item, item.attachments),
	);
	const form = useEntryForm({
		accountId: item.accountId,
		start,
		before: item,
	});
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
			onSave={(finished) => saveEdit(form.changeOf(finished), form.files)}
			className="[--form-label:var(--spacing-label)] has-[[data-slot=field-aside]]:[--form-aside:1.875rem] [&_[data-slot=field-aside]]:-mr-1.5 phone:[&_[data-slot=field-aside]]:mr-0"
		/>
	);
}
